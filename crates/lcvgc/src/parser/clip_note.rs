use nom::bytes::complete::tag;
use nom::combinator::opt;
use nom::IResult;

use crate::ast::clip_note::NoteEvent;
use crate::ast::doc::{ExampleRender, KeywordList, SyntaxDoc};
use crate::domain::chord::ChordSuffix;
use crate::domain::pitch::NoteName;
use crate::parser::common::{
    natural_note_name, note_name, parse_note_value, parse_u8, relocate_failure,
};

/// 最長一致戦略でコードサフィックスをパースする。
/// nomの21要素タプル制限内に収めるため、2つのネストされたalt()呼び出しに分割。
///
/// Parse a chord suffix using longest-match strategy.
/// Split into two nested alt() calls to stay within nom's 21-element tuple limit.
fn parse_chord_suffix(input: &str) -> IResult<&str, ChordSuffix> {
    use nom::branch::alt;

    alt((
        alt((
            |i| tag("mMaj7")(i).map(|(r, _)| (r, ChordSuffix::MinMaj7)),
            |i| tag("mM7")(i).map(|(r, _)| (r, ChordSuffix::MinMaj7)),
            |i| tag("Maj7#5")(i).map(|(r, _)| (r, ChordSuffix::AugMaj7)),
            |i| tag("M7#5")(i).map(|(r, _)| (r, ChordSuffix::AugMaj7)),
            |i| tag("Maj7")(i).map(|(r, _)| (r, ChordSuffix::Maj7)),
            |i| tag("M7")(i).map(|(r, _)| (r, ChordSuffix::Maj7)),
            |i| tag("m7b5")(i).map(|(r, _)| (r, ChordSuffix::Min7b5)),
            |i| tag("dim7")(i).map(|(r, _)| (r, ChordSuffix::Dim7)),
            |i| tag("add9")(i).map(|(r, _)| (r, ChordSuffix::Add9)),
            |i| tag("m13")(i).map(|(r, _)| (r, ChordSuffix::Min13)),
            |i| tag("sus4")(i).map(|(r, _)| (r, ChordSuffix::Sus4)),
            |i| tag("sus2")(i).map(|(r, _)| (r, ChordSuffix::Sus2)),
            |i| tag("Maj")(i).map(|(r, _)| (r, ChordSuffix::Maj)),
        )),
        alt((
            |i| tag("m7")(i).map(|(r, _)| (r, ChordSuffix::Min7)),
            |i| tag("m9")(i).map(|(r, _)| (r, ChordSuffix::Min9)),
            |i| tag("m6")(i).map(|(r, _)| (r, ChordSuffix::Min6)),
            |i| tag("dim")(i).map(|(r, _)| (r, ChordSuffix::Dim)),
            |i| tag("aug")(i).map(|(r, _)| (r, ChordSuffix::Aug)),
            |i| tag("M")(i).map(|(r, _)| (r, ChordSuffix::Maj)),
            |i| tag("13")(i).map(|(r, _)| (r, ChordSuffix::Thirteenth)),
            |i| tag("7")(i).map(|(r, _)| (r, ChordSuffix::Dom7)),
            |i| tag("6")(i).map(|(r, _)| (r, ChordSuffix::Sixth)),
            |i| tag("9")(i).map(|(r, _)| (r, ChordSuffix::Ninth)),
            |i| tag("m")(i).map(|(r, _)| (r, ChordSuffix::Min)),
        )),
    ))(input)
}

/// コード名・単音の根音をパースする。
/// `cs` は C# の別名だが、`csus4` のように幹音の直後に `sus` が続く場合は
/// 「幹音 + sus」（C sus4）と解釈する。C# sus4 は `cssus4` / `c#sus4` と書く。
///
/// Parse the root of a chord name or single note.
/// `cs` is an alias for C#, but when `sus` follows a natural note (e.g. `csus4`)
/// it is read as "natural + sus" (C sus4). Write C# sus4 as `cssus4` / `c#sus4`.
///
/// # Arguments
/// * `input` - 根音から始まる入力 / Input starting at the root note
///
/// # Returns
/// 残りの入力と根音 / The remaining input and the root note
fn chord_root(input: &str) -> IResult<&str, NoteName> {
    use nom::branch::alt;
    use nom::combinator::peek;
    use nom::sequence::terminated;

    alt((terminated(natural_note_name, peek(tag("sus"))), note_name))(input)
}

/// オクターブとデュレーションをパースする: `:oct:dur`、`::dur`、`:oct`、または何もなし。
/// (octave, duration, dotted) を返す。
///
/// Parse octave and duration: `:oct:dur`, `::dur`, `:oct`, or nothing.
/// Returns (octave, duration, dotted).
fn parse_oct_dur(input: &str) -> IResult<&str, (Option<u8>, Option<u16>, bool)> {
    // コロンなし → 何もなし
    // No colon at all -> nothing
    let (input, first_colon) = opt(tag(":"))(input)?;
    if first_colon.is_none() {
        return Ok((input, (None, None, false)));
    }

    // 最初の ':' の後、直後に2番目の ':' があるか確認（::dur のケース）
    // After first ':', check for immediate second ':'  (::dur case)
    let (input, second_colon) = opt(tag(":"))(input)?;
    if second_colon.is_some() {
        // ::dur のパース
        // ::dur
        let (input, dur) = parse_note_value(input)?;
        let (input, dotted) = opt(tag("."))(input)?;
        return Ok((input, (None, Some(dur), dotted.is_some())));
    }

    // オクターブをパース
    // Parse octave
    let (input, oct) = parse_u8(input)?;

    // 2番目のコロンを確認
    // Check for second colon
    let (input, second_colon) = opt(tag(":"))(input)?;
    if second_colon.is_none() {
        let (input, dotted) = opt(tag("."))(input)?;
        return Ok((input, (Some(oct), None, dotted.is_some())));
    }

    // デュレーションをパース
    // Parse duration
    let (input, dur) = parse_note_value(input)?;
    let (input, dotted) = opt(tag("."))(input)?;
    Ok((input, (Some(oct), Some(dur), dotted.is_some())))
}

/// 休符をパースする: `r` の後に任意で `:dur` が続く
///
/// Parse a rest: `r` optionally followed by `:dur`
fn parse_rest(input: &str) -> IResult<&str, NoteEvent> {
    let (input, _) = tag("r")(input)?;
    let (input, colon) = opt(tag(":"))(input)?;
    if colon.is_none() {
        return Ok((
            input,
            NoteEvent::Rest {
                duration: None,
                dotted: false,
            },
        ));
    }
    let (input, dur) = parse_note_value(input)?;
    let (input, dotted) = opt(tag("."))(input)?;
    Ok((
        input,
        NoteEvent::Rest {
            duration: Some(dur),
            dotted: dotted.is_some(),
        },
    ))
}

/// ノートイベントをパースする: 単音、コード名、または休符。
///
/// Parse a note event: single note, chord name, or rest.
///
/// # Arguments
/// * `input` - 音符または休符から始まる入力 / Input starting at a note or a rest
///
/// # Returns
/// 残りの入力とノートイベント / The remaining input and the note event
///
/// # Errors
/// - 音符でも休符でもない場合は `nom::Err::Error`
///   / `nom::Err::Error` when the input is neither a note nor a rest
/// - 音価が 0 または大きすぎる場合は、`input` の先頭を指す `nom::Err::Failure`
///   / `nom::Err::Failure` at `input` when the note value is 0 or too large
pub fn parse_note_event(input: &str) -> IResult<&str, NoteEvent> {
    parse_rest_or_pitch(input).map_err(|e| relocate_failure(e, input))
}

/// 休符、単音、コード名の順に試す。`Failure` の位置は使えない音価の数字を指す。
///
/// Try a rest, then a single note or chord name. A `Failure` points at the
/// number of the invalid note value.
fn parse_rest_or_pitch(input: &str) -> IResult<&str, NoteEvent> {
    // まず休符を試みる
    // Try rest first
    if input.starts_with('r') && !input.starts_with("r#") {
        // 休符の可能性がある。'r' は本システムでは有効な音名ではない
        // 'r' の次の文字がコロン、スペース、末尾、またはノートらしくない文字か確認
        // NoteNameに 'r' はないため、parse_rest で処理できる
        // Could be rest, but 'r' is not a valid note name in our system
        // Actually check: if next char after 'r' is colon, space, end, or nothing note-like
        // In our NoteName there's no 'r', so parse_rest should work
        // 使えない音価 (`Failure`) は、音名として読み直さずそのまま返す。
        // An invalid note value (`Failure`) is returned rather than retried as a note.
        match parse_rest(input) {
            Err(nom::Err::Error(_)) => {}
            result => return result,
        }
    }

    // 音名をパース
    // Parse note name
    let (input, name) = chord_root(input)?;

    // コードサフィックスを試みる（最長一致）
    // Try chord suffix (longest match)
    let (input, suffix) = opt(parse_chord_suffix)(input)?;

    // オクターブ/デュレーションをパース
    // Parse octave/duration
    let (input, (octave, duration, dotted)) = parse_oct_dur(input)?;

    match suffix {
        Some(s) => Ok((
            input,
            NoteEvent::ChordName {
                root: name,
                suffix: s,
                octave,
                duration,
                dotted,
                arpeggio: None,
            },
        )),
        None => Ok((
            input,
            NoteEvent::Single {
                name,
                octave,
                duration,
                dotted,
            },
        )),
    }
}

/// この構文の説明と例文（文法チュートリアルの素材。`lsp::tutorial` が集める）
/// Syntax docs for this parser (tutorial material collected by `lsp::tutorial`).
pub const DOCS: &[SyntaxDoc] = &[
    SyntaxDoc {
        id: "clip_note.single",
        title_ja: "単音 音名:オクターブ:音価",
        title_en: "Single note NOTE:OCTAVE:LENGTH",
        desc_ja: &[
            "記法: 楽器名 音名:オクターブ:音価 ...（音名は小文字）",
            "音価: 1=全音符 2=2分 4=4分 8=8分 16=16分。",
            "シャープは cs（c# も可）、フラットは eb のように書く。",
        ],
        desc_en: &[
            "Syntax: INSTRUMENT NOTE:OCTAVE:LENGTH ... (lowercase note names)",
            "Length: 1=whole 2=half 4=quarter 8=eighth 16=sixteenth.",
            "Write sharps as cs (c# also works) and flats as eb.",
        ],
        example: "clip note_demo [bars 1] {\n\tbass c:3:4 eb:3:4 fs:3:4 g:3:4\n}",
        render: ExampleRender::Live,
        list: Some(KeywordList::NoteNames),
    },
    SyntaxDoc {
        id: "clip_note.rest_dotted",
        title_ja: "休符と付点",
        title_en: "Rests and dotted notes",
        desc_ja: &[
            "休符: r:音価（例: r:8）。音価を省くと直前の音価を引き継ぐ。",
            "付点: 音価の後ろに . を付ける（例: c:3:4. は付点 4 分）。",
        ],
        desc_en: &[
            "Rest: r:LENGTH (e.g. r:8). Without a length it carries the previous one.",
            "Dotted: append . to the length (c:3:4. is a dotted quarter).",
        ],
        example: "clip rest_demo [bars 1] {\n\tbass c:3:4. r:8 g:3:4 r:4\n}",
        render: ExampleRender::Live,
        list: None,
    },
    SyntaxDoc {
        id: "clip_note.chord_name",
        title_ja: "コード名 根音+種類:オクターブ:音価",
        title_en: "Chord name ROOT+TYPE:OCTAVE:LENGTH",
        desc_ja: &[
            "記法: 楽器名 根音種類:オクターブ:音価（例: cm7:4:2, gM7:3:2）",
            "根音の直後に種類を続ける。M7 と Maj7 のように別名もある。",
            "csus4 は C sus4、cssus4 は C# sus4 と読む。",
        ],
        desc_en: &[
            "Syntax: INSTRUMENT ROOTTYPE:OCTAVE:LENGTH (e.g. cm7:4:2, gM7:3:2)",
            "The type follows the root directly. Aliases exist (M7 = Maj7).",
            "csus4 is C sus4; cssus4 is C# sus4.",
        ],
        example: "clip chord_demo [bars 1] {\n\tlead cm7:4:2 gM7:3:2\n}",
        render: ExampleRender::Live,
        list: Some(KeywordList::ChordSuffixes),
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::pitch::NoteName;

    // --- Single note tests ---

    #[test]
    fn test_single_full() {
        assert_eq!(
            parse_note_event("c:3:8"),
            Ok((
                "",
                NoteEvent::Single {
                    name: NoteName::C,
                    octave: Some(3),
                    duration: Some(8),
                    dotted: false,
                }
            ))
        );
    }

    #[test]
    fn test_single_oct_omitted() {
        assert_eq!(
            parse_note_event("c::8"),
            Ok((
                "",
                NoteEvent::Single {
                    name: NoteName::C,
                    octave: None,
                    duration: Some(8),
                    dotted: false,
                }
            ))
        );
    }

    #[test]
    fn test_single_both_omitted() {
        assert_eq!(
            parse_note_event("c"),
            Ok((
                "",
                NoteEvent::Single {
                    name: NoteName::C,
                    octave: None,
                    duration: None,
                    dotted: false,
                }
            ))
        );
    }

    #[test]
    fn test_single_oct_only() {
        assert_eq!(
            parse_note_event("c:3"),
            Ok((
                "",
                NoteEvent::Single {
                    name: NoteName::C,
                    octave: Some(3),
                    duration: None,
                    dotted: false,
                }
            ))
        );
    }

    // --- Chord name tests ---

    #[test]
    fn test_chord_full() {
        assert_eq!(
            parse_note_event("cm7:4:2"),
            Ok((
                "",
                NoteEvent::ChordName {
                    root: NoteName::C,
                    suffix: ChordSuffix::Min7,
                    octave: Some(4),
                    duration: Some(2),
                    dotted: false,
                    arpeggio: None,
                }
            ))
        );
    }

    #[test]
    fn test_chord_name_only() {
        assert_eq!(
            parse_note_event("cm7"),
            Ok((
                "",
                NoteEvent::ChordName {
                    root: NoteName::C,
                    suffix: ChordSuffix::Min7,
                    octave: None,
                    duration: None,
                    dotted: false,
                    arpeggio: None,
                }
            ))
        );
    }

    #[test]
    fn test_chord_oct_omitted() {
        assert_eq!(
            parse_note_event("cm7::2"),
            Ok((
                "",
                NoteEvent::ChordName {
                    root: NoteName::C,
                    suffix: ChordSuffix::Min7,
                    octave: None,
                    duration: Some(2),
                    dotted: false,
                    arpeggio: None,
                }
            ))
        );
    }

    #[test]
    fn test_maj7_alias() {
        let expected = NoteEvent::ChordName {
            root: NoteName::C,
            suffix: ChordSuffix::Maj7,
            octave: Some(4),
            duration: Some(2),
            dotted: false,
            arpeggio: None,
        };
        assert_eq!(parse_note_event("cMaj7:4:2"), Ok(("", expected.clone())));
        assert_eq!(parse_note_event("cM7:4:2"), Ok(("", expected)));
    }

    #[test]
    fn test_min_maj7() {
        assert_eq!(
            parse_note_event("cmMaj7:4:2"),
            Ok((
                "",
                NoteEvent::ChordName {
                    root: NoteName::C,
                    suffix: ChordSuffix::MinMaj7,
                    octave: Some(4),
                    duration: Some(2),
                    dotted: false,
                    arpeggio: None,
                }
            ))
        );
    }

    #[test]
    fn test_aug_maj7_alias() {
        let expected = NoteEvent::ChordName {
            root: NoteName::Eb,
            suffix: ChordSuffix::AugMaj7,
            octave: Some(3),
            duration: Some(2),
            dotted: false,
            arpeggio: None,
        };
        // M7#5 と Maj7#5 は同じ AugMaj7
        assert_eq!(parse_note_event("ebM7#5:3:2"), Ok(("", expected.clone())));
        assert_eq!(parse_note_event("ebMaj7#5:3:2"), Ok(("", expected)));
    }

    // --- Rest tests ---

    #[test]
    fn test_rest() {
        assert_eq!(
            parse_note_event("r"),
            Ok((
                "",
                NoteEvent::Rest {
                    duration: None,
                    dotted: false
                }
            ))
        );
    }

    #[test]
    fn test_rest_with_duration() {
        assert_eq!(
            parse_note_event("r:8"),
            Ok((
                "",
                NoteEvent::Rest {
                    duration: Some(8),
                    dotted: false
                }
            ))
        );
    }

    // --- Dotted ---

    #[test]
    fn test_dotted() {
        assert_eq!(
            parse_note_event("c:3:4."),
            Ok((
                "",
                NoteEvent::Single {
                    name: NoteName::C,
                    octave: Some(3),
                    duration: Some(4),
                    dotted: true,
                }
            ))
        );
    }

    // --- Sharp/flat chord ---

    #[test]
    fn test_flat_chord() {
        assert_eq!(
            parse_note_event("ebm7:3:4"),
            Ok((
                "",
                NoteEvent::ChordName {
                    root: NoteName::Eb,
                    suffix: ChordSuffix::Min7,
                    octave: Some(3),
                    duration: Some(4),
                    dotted: false,
                    arpeggio: None,
                }
            ))
        );
    }

    // --- m suffix (minor without number) ---

    #[test]
    fn test_minor_chord() {
        // 'm' alone should NOT match as Min because it's not in our suffix list standalone
        // Actually we need 'm' -> Min. Let me check the spec...
        // The spec says: `min`(なし、`m`のみ) and `m` is in the list
        // So `cm` should be ChordName { C, Min, ... }
        assert_eq!(
            parse_note_event("cm"),
            Ok((
                "",
                NoteEvent::ChordName {
                    root: NoteName::C,
                    suffix: ChordSuffix::Min,
                    octave: None,
                    duration: None,
                    dotted: false,
                    arpeggio: None,
                }
            ))
        );
    }

    // --- `s` 別名と sus の曖昧さ / `s` alias vs sus ambiguity ---

    #[test]
    fn test_single_s_alias() {
        assert_eq!(
            parse_note_event("cs:3"),
            Ok((
                "",
                NoteEvent::Single {
                    name: NoteName::Cs,
                    octave: Some(3),
                    duration: None,
                    dotted: false,
                }
            ))
        );
    }

    #[test]
    fn test_natural_root_sus_wins_over_s_alias() {
        // `csus4` は `cs` + `us4` ではなく C sus4
        // `csus4` is C sus4, not `cs` + `us4`
        for (input, root, suffix) in [
            ("csus4", NoteName::C, ChordSuffix::Sus4),
            ("dsus2", NoteName::D, ChordSuffix::Sus2),
            ("fsus4", NoteName::F, ChordSuffix::Sus4),
            ("gsus2", NoteName::G, ChordSuffix::Sus2),
            ("asus4", NoteName::A, ChordSuffix::Sus4),
        ] {
            assert_eq!(
                parse_note_event(input),
                Ok((
                    "",
                    NoteEvent::ChordName {
                        root,
                        suffix,
                        octave: None,
                        duration: None,
                        dotted: false,
                        arpeggio: None,
                    }
                )),
                "failed for: {}",
                input
            );
        }
    }

    #[test]
    fn test_s_alias_root_sus() {
        // `cssus4` は C# sus4 / `cssus4` is C# sus4
        assert_eq!(
            parse_note_event("cssus4:3:4"),
            Ok((
                "",
                NoteEvent::ChordName {
                    root: NoteName::Cs,
                    suffix: ChordSuffix::Sus4,
                    octave: Some(3),
                    duration: Some(4),
                    dotted: false,
                    arpeggio: None,
                }
            ))
        );
    }

    #[test]
    fn test_s_alias_root_other_suffix() {
        // `csm7` は C#m7 / `csm7` is C#m7
        assert_eq!(
            parse_note_event("csm7"),
            Ok((
                "",
                NoteEvent::ChordName {
                    root: NoteName::Cs,
                    suffix: ChordSuffix::Min7,
                    octave: None,
                    duration: None,
                    dotted: false,
                    arpeggio: None,
                }
            ))
        );
    }

    /// 構文ドキュメントの例文がパーサで最後まで解析できる
    /// Every syntax-doc example parses fully.
    #[test]
    fn docs_examples_parse() {
        assert!(!DOCS.is_empty());
        crate::parser::assert_docs_parse(DOCS);
    }

    /// 音価 0 と桁あふれは、要素の先頭を指す `Failure` になる。
    /// A zero or overflowing note value is a `Failure` at the start of the element.
    #[test]
    fn invalid_note_value_fails_at_element_start() {
        for input in [
            "c:3:0",
            "c:3:0.",
            "c::0",
            "c:3:00 d",
            "cm7:4:0",
            "cm7::0",
            "r:0",
            "r:0.",
            "c:3:99999",
            "r:99999",
        ] {
            match parse_note_event(input) {
                Err(nom::Err::Failure(e)) => assert_eq!(e.input, input),
                other => panic!("{input}: {other:?}"),
            }
        }
    }

    /// オクターブの 0 は有効な値なので、今までどおり読める。
    /// Zero is a valid octave and is still accepted.
    #[test]
    fn octave_zero_is_accepted() {
        for (input, expected_duration) in [("c:0", None), ("c:0:4", Some(4))] {
            match parse_note_event(input) {
                Ok((
                    "",
                    NoteEvent::Single {
                        octave: Some(0),
                        duration,
                        ..
                    },
                )) => assert_eq!(duration, expected_duration, "{input}"),
                other => panic!("{input}: {other:?}"),
            }
        }
        assert!(matches!(
            parse_note_event("cm7:0"),
            Ok((
                "",
                NoteEvent::ChordName {
                    octave: Some(0),
                    duration: None,
                    ..
                }
            ))
        ));
    }
}
