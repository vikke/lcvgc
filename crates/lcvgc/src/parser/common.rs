use nom::{
    branch::alt,
    bytes::complete::{tag, take_while, take_while1},
    character::complete::{char, digit1, multispace1, one_of},
    combinator::{map, map_opt, map_res, opt, value},
    error::{Error, ErrorKind},
    multi::many0,
    IResult,
};

use crate::ast::common::*;
use crate::ast::doc::{ExampleRender, SyntaxDoc};
use crate::ast::keyword::{reserved_keywords, Keyword};
use crate::domain::pitch::{NoteName, Octave};

/// 空白とコメント（行コメント `//` およびブロックコメント `/* */`）を消費する
/// Consume whitespace and comments (line comments `//` and block comments `/* */`).
pub fn ws(input: &str) -> IResult<&str, ()> {
    let (input, _) = many0(alt((
        value((), multispace1),
        value((), line_comment),
        value((), block_comment),
    )))(input)?;
    Ok((input, ()))
}

/// 行コメントをパースする: `// ...`
/// Parse a line comment: `// ...`
fn line_comment(input: &str) -> IResult<&str, &str> {
    let (input, _) = tag("//")(input)?;
    let (input, comment) = take_while(|c| c != '\n')(input)?;
    Ok((input, comment))
}

/// ブロックコメントをパースする: `/* ... */`（ネスト対応）
/// Parse a block comment: `/* ... */` with nested comment support.
///
/// Supports arbitrary nesting depth (e.g. `/* outer /* inner */ outer */`).
///
/// # Returns
/// - `Ok((remaining, ()))` on success
/// - `Err` if the opening `/*` is not found or comments are not properly closed
fn block_comment(input: &str) -> IResult<&str, ()> {
    let (input, _) = tag("/*")(input)?;
    let mut remaining = input;
    let mut depth: u32 = 1;
    while depth > 0 {
        let open = remaining.find("/*");
        let close = remaining.find("*/");
        match (open, close) {
            // Found both: process whichever comes first
            (Some(o), Some(c)) if o < c => {
                depth += 1;
                remaining = &remaining[o + 2..];
            }
            (_, Some(c)) => {
                depth -= 1;
                remaining = &remaining[c + 2..];
            }
            // No closing `*/` found: unclosed comment
            (_, None) => {
                return Err(nom::Err::Error(nom::error::Error::new(
                    input,
                    nom::error::ErrorKind::Tag,
                )));
            }
        }
    }
    Ok((remaining, ()))
}

/// 識別子をパースする（英字・数字・アンダースコア。先頭は英字またはアンダースコア）
/// Parse an identifier (letters, digits, underscores; must start with letter or underscore).
pub fn identifier(input: &str) -> IResult<&str, &str> {
    let start = input;
    let (input, _) = take_while1(|c: char| c.is_ascii_alphabetic() || c == '_')(input)?;
    let (input, _) = take_while(|c: char| c.is_ascii_alphanumeric() || c == '_')(input)?;
    let matched = &start[..start.len() - input.len()];
    Ok((input, matched))
}

/// 語を 1 つ読み、キーワードの enum の variant に変換する
///
/// 識別子と同じ範囲（英字・数字・アンダースコア）を 1 語として読み、綴りが完全に
/// 一致したときだけ成功する。後に続く空白は消費も検査もしない。`>>` のような記号は
/// 識別子ではないので、この関数では読めない。
///
/// Read one word and convert it to a variant of a keyword enum.
///
/// The word spans the same characters as an identifier (letters, digits,
/// underscores) and must match a spelling exactly. Following whitespace is
/// neither consumed nor checked. Symbols such as `>>` are not identifiers and
/// cannot be read by this function.
///
/// # Arguments
/// * `input` - 語の先頭から始まる入力 / Input starting at the word
///
/// # Returns
/// 残り入力と variant / The remaining input and the variant
///
/// # Errors
/// 語が無い、または未知の語なら、語の先頭を指す `nom::Err::Error`（`alt` や `opt` で
/// 回復できる）
/// `nom::Err::Error` at the start of the word if there is no word or it is
/// unknown, so `alt` and `opt` can recover
pub fn keyword<K: Keyword>(input: &str) -> IResult<&str, K> {
    map_opt(identifier, K::from_keyword)(input)
}

/// 入力の先頭と前方一致するキーワードを読む。複数が一致するときは最も長い綴りを選ぶ。
///
/// 語の終わりは確認しないので、`repeatx` は `Repeat` と残り `x` になる。続きの構文の
/// 失敗位置をキーワードの直後に保ちたい分岐で使う。それ以外では `keyword` を使う。
///
/// Reads a keyword that prefixes the input, choosing the longest spelling when
/// several match.
///
/// The end of the word is not checked, so `repeatx` yields `Repeat` with `x`
/// remaining. Use this for dispatches that must keep the failure position of the
/// following syntax right after the keyword; use `keyword` otherwise.
///
/// # Arguments
/// * `input` - 入力 / Input
///
/// # Returns
/// 残りの入力とキーワード / The remaining input and the keyword
///
/// # Errors
/// どのキーワードとも一致しない場合、入力の先頭を指す `Err::Error`
/// `Err::Error` at the start of the input when no keyword matches
pub fn keyword_prefix<K: Keyword>(input: &str) -> IResult<&str, K> {
    K::all()
        .iter()
        .copied()
        .filter(|k| input.starts_with(k.keyword()))
        .max_by_key(|k| k.keyword().len())
        .map(|k| (&input[k.keyword().len()..], k))
        .ok_or_else(|| nom::Err::Error(nom::error::Error::new(input, nom::error::ErrorKind::Tag)))
}

/// 予約語でない識別子をパースする
/// Parse an identifier that is not a reserved keyword.
pub fn non_reserved_identifier(input: &str) -> IResult<&str, &str> {
    let (rest, ident) = identifier(input)?;
    if is_reserved(ident) {
        Err(nom::Err::Error(nom::error::Error::new(
            input,
            nom::error::ErrorKind::Tag,
        )))
    } else {
        Ok((rest, ident))
    }
}

/// 文字列が予約語かどうかを判定する
/// Check if a string is a reserved keyword.
pub fn is_reserved(s: &str) -> bool {
    reserved_keywords().contains(&s)
}

/// 音名をパースする（すべて小文字）
/// 順序が重要: 2文字の音名（c#, cs, db等）を先に試し、その後1文字の音名を試す。
/// シャープは `c#` と `cs` のどちらでも書ける（`s` 形式は英字のみで nvim の補完が効くため）。
/// nomの21要素タプル制限内に収めるため、2文字と1文字でalt()を分けている。
///
/// Parse a note name (all lowercase).
/// Order matters: try two-char names first (c#, cs, db, etc.), then single-char.
/// Sharps may be written as either `c#` or `cs` (the `s` form is letters-only,
/// so nvim completion works on it).
/// Split into nested alt() calls to stay within nom's 21-element tuple limit.
pub fn note_name(input: &str) -> IResult<&str, NoteName> {
    alt((two_char_note_name, natural_note_name))(input)
}

/// 2文字の音名（シャープ・フラット）をパースする
/// Parse a two-character note name (sharps and flats).
fn two_char_note_name(input: &str) -> IResult<&str, NoteName> {
    alt((
        value(NoteName::Cs, tag("c#")),
        value(NoteName::Cs, tag("cs")),
        value(NoteName::Db, tag("db")),
        value(NoteName::Ds, tag("d#")),
        value(NoteName::Ds, tag("ds")),
        value(NoteName::Eb, tag("eb")),
        value(NoteName::Fs, tag("f#")),
        value(NoteName::Fs, tag("fs")),
        value(NoteName::Gb, tag("gb")),
        value(NoteName::Gs, tag("g#")),
        value(NoteName::Gs, tag("gs")),
        value(NoteName::Ab, tag("ab")),
        value(NoteName::As, tag("a#")),
        value(NoteName::As, tag("as")),
        value(NoteName::Bb, tag("bb")),
    ))(input)
}

/// 1文字の音名（幹音）をパースする
/// Parse a single-character note name (natural).
pub fn natural_note_name(input: &str) -> IResult<&str, NoteName> {
    alt((
        value(NoteName::C, tag("c")),
        value(NoteName::D, tag("d")),
        value(NoteName::E, tag("e")),
        value(NoteName::F, tag("f")),
        value(NoteName::G, tag("g")),
        value(NoteName::A, tag("a")),
        value(NoteName::B, tag("b")),
    ))(input)
}

/// オクターブ番号（0-9）をパースする
/// Parse an octave number (0-9).
pub fn octave(input: &str) -> IResult<&str, Octave> {
    map(one_of("0123456789"), |c: char| {
        Octave(c.to_digit(10).unwrap() as u8)
    })(input)
}

/// 音価をパースする: 1, 2, 4, 8, 16。`.` が続く場合は付点音符
/// Parse a duration value: 1, 2, 4, 8, 16, optionally followed by `.` for dotted.
pub fn duration(input: &str) -> IResult<&str, Duration> {
    let (input, num) = alt((
        value(16u16, tag("16")),
        value(1u16, tag("1")),
        value(2u16, tag("2")),
        value(4u16, tag("4")),
        value(8u16, tag("8")),
    ))(input)?;

    let (input, dotted) = opt(char('.'))(input)?;

    let dur = match (num, dotted.is_some()) {
        (1, false) => Duration::Whole,
        (2, false) => Duration::Half,
        (4, false) => Duration::Quarter,
        (8, false) => Duration::Eighth,
        (16, false) => Duration::Sixteenth,
        (1, true) => Duration::Dotted(DottedInner::Whole),
        (2, true) => Duration::Dotted(DottedInner::Half),
        (4, true) => Duration::Dotted(DottedInner::Quarter),
        (8, true) => Duration::Dotted(DottedInner::Eighth),
        (16, true) => Duration::Dotted(DottedInner::Sixteenth),
        _ => unreachable!(),
    };

    Ok((input, dur))
}

/// u32整数をパースする
/// Parse a u32 integer.
pub fn parse_u32(input: &str) -> IResult<&str, u32> {
    map_res(digit1, |s: &str| s.parse::<u32>())(input)
}

/// u8整数をパースする
/// Parse a u8 integer.
pub fn parse_u8(input: &str) -> IResult<&str, u8> {
    map_res(digit1, |s: &str| s.parse::<u8>())(input)
}

/// u16整数をパースする
/// Parse a u16 integer.
pub fn parse_u16(input: &str) -> IResult<&str, u16> {
    map_res(digit1, |s: &str| s.parse::<u16>())(input)
}

/// 音価の数字をパースする。付点は含まない。
///
/// 数字があるのに音価として使えない場合は、後続の処理が別の構文として読み直さない
/// ように `Failure` にする。
///
/// Parse the number of a note value, without the dot.
///
/// A number that cannot be a note value is a `Failure`, so that callers do not
/// go on to try it as other syntax.
///
/// # Arguments
/// * `input` - 音価の数字から始まる入力 / Input starting at the number
///
/// # Returns
/// 残りの入力と 1 以上の音価 / The remaining input and a note value of 1 or more
///
/// # Errors
/// - 数字が無い場合は `nom::Err::Error` / `nom::Err::Error` when there is no digit
/// - 0 または `u16` に収まらない場合は、数字の先頭を指す `nom::Err::Failure`
///   / `nom::Err::Failure` at the number when it is 0 or does not fit in `u16`
pub fn parse_note_value(input: &str) -> IResult<&str, u16> {
    let (rest, digits) = digit1(input)?;
    match digits.parse::<u16>() {
        Ok(value) if value > 0 => Ok((rest, value)),
        _ => Err(nom::Err::Failure(Error::new(input, ErrorKind::Verify))),
    }
}

/// `Failure` の位置を `at` に付け替える。`Error` はそのまま返す。
///
/// 要素の途中で見つかった誤りを、要素全体が診断に出る位置で報告するために使う。
///
/// Move a `Failure` to `at`, leaving an `Error` as it is. Used to report a
/// mistake found inside an element at a position that shows the whole element.
///
/// # Arguments
/// * `err` - 元のエラー / The original error
/// * `at` - 新しい失敗位置から始まる入力 / Input starting at the new position
///
/// # Returns
/// 位置を付け替えたエラー / The error with its position replaced
pub fn relocate_failure<'a>(
    err: nom::Err<Error<&'a str>>,
    at: &'a str,
) -> nom::Err<Error<&'a str>> {
    match err {
        nom::Err::Failure(e) => nom::Err::Failure(Error::new(at, e.code)),
        other => other,
    }
}

/// 1つ以上の空白文字（およびコメント）を消費する
/// Consume at least one whitespace character (and any comments).
pub fn ws1(input: &str) -> IResult<&str, ()> {
    let (input, _) = multispace1(input)?;
    let (input, _) = ws(input)?;
    Ok((input, ()))
}

/// 引用符なしのパス文字列をパースする: 行末まで取得し、末尾をtrimする
/// Parse an unquoted path string: reads until end of line and trims trailing whitespace
///
/// # Returns
/// パス文字列のスライス / Path string slice
pub fn path_string(input: &str) -> IResult<&str, &str> {
    let (remaining, taken) = take_while(|c| c != '\n')(input)?;
    let trimmed = taken.trim();
    if trimmed.is_empty() {
        return Err(nom::Err::Error(nom::error::Error::new(
            input,
            nom::error::ErrorKind::TakeWhile1,
        )));
    }
    Ok((remaining, trimmed))
}

/// 引用符付き文字列をパースする: "..."
/// Parse a quoted string: "..."
pub fn quoted_string(input: &str) -> IResult<&str, &str> {
    let (input, _) = char('"')(input)?;
    let (input, s) = take_while(|c| c != '"')(input)?;
    let (input, _) = char('"')(input)?;
    Ok((input, s))
}

/// 数値リテラルまたは変数参照のどちらかを表す型
/// Represents either a numeric literal or a variable reference
#[derive(Debug, Clone, PartialEq)]
pub enum Either<L, R> {
    /// 数値リテラル / Numeric literal
    Left(L),
    /// 変数参照（識別子）/ Variable reference (identifier)
    Right(R),
}

/// u8リテラルまたは変数参照（識別子）をパースする（§6 変数展開）
/// Parse a u8 literal or a variable reference (identifier) (§6 variable expansion)
///
/// 数値を優先的にパースし、失敗した場合は識別子をフォールバックとして試行する。
/// Tries to parse a number first; falls back to an identifier on failure.
pub fn parse_u8_or_identifier(input: &str) -> IResult<&str, Either<u8, &str>> {
    if let Ok((rest, val)) = parse_u8(input) {
        Ok((rest, Either::Left(val)))
    } else {
        let (rest, ident) = identifier(input)?;
        Ok((rest, Either::Right(ident)))
    }
}

/// 閉じブレース `}` の前までを取得してtrimする引用符なし値パーサー
/// Parse an unquoted value: reads until `}` and trims surrounding whitespace
///
/// # Returns
/// trim済みの値文字列 / Trimmed value string
pub fn unquoted_value(input: &str) -> IResult<&str, &str> {
    let (remaining, taken) = take_while(|c| c != '}')(input)?;
    let trimmed = taken.trim();
    if trimmed.is_empty() {
        return Err(nom::Err::Error(nom::error::Error::new(
            input,
            nom::error::ErrorKind::TakeWhile1,
        )));
    }
    Ok((remaining, trimmed))
}

/// この構文の説明と例文（文法チュートリアルの素材。`lsp::tutorial` が集める）
/// Syntax docs for this parser (tutorial material collected by `lsp::tutorial`).
pub const DOCS: &[SyntaxDoc] = &[SyntaxDoc {
    id: "common.comment",
    title_ja: "コメント",
    title_en: "Comments",
    desc_ja: &[
        "// から行末までが行コメント（文の後ろにも書ける）",
        "/* と */ で囲むとブロックコメント。複数行にまたがってよい",
        "ブロックコメントは入れ子にできる",
    ],
    desc_en: &[
        "// starts a line comment that runs to the end of the line",
        "/* ... */ is a block comment and may span multiple lines",
        "Block comments can be nested",
    ],
    example: "// line comment\ntempo 120 // after a statement\n\n/* block comment */\n\n/*\n\tmulti-line block comment\n\t/* nested */\n*/",
    render: ExampleRender::Live,
    list: None,
}];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::clip_arpeggio::ArpeggioDirection;
    use crate::ast::clip_options::OctaveShiftToken;
    use crate::ast::device::DeviceKeyword;
    use pretty_assertions::assert_eq;

    #[test]
    fn test_ws_spaces() {
        assert_eq!(ws("   rest"), Ok(("rest", ())));
    }

    #[test]
    fn test_ws_comment() {
        assert_eq!(ws("// comment\nrest"), Ok(("rest", ())));
    }

    #[test]
    fn test_ws_mixed() {
        assert_eq!(ws("  // comment\n  rest"), Ok(("rest", ())));
    }

    #[test]
    fn test_ws_empty() {
        assert_eq!(ws("rest"), Ok(("rest", ())));
    }

    #[test]
    fn test_identifier() {
        assert_eq!(identifier("bass_a rest"), Ok((" rest", "bass_a")));
        assert_eq!(identifier("tr808"), Ok(("", "tr808")));
        assert_eq!(identifier("_private"), Ok(("", "_private")));
    }

    #[test]
    fn test_identifier_starts_with_digit_fails() {
        assert!(identifier("808tr").is_err());
    }

    /// 語全体が一致したときだけ variant になり、続く文字は読み残す。
    /// Only a whole-word match yields a variant; what follows is left unread.
    #[test]
    fn keyword_matches_whole_words() {
        assert_eq!(keyword("port IAC"), Ok((" IAC", DeviceKeyword::Port)));
        assert_eq!(keyword("up,8)"), Ok((",8)", ArpeggioDirection::Up)));
        assert_eq!(keyword("updown)"), Ok((")", ArpeggioDirection::UpDown)));
    }

    /// 未知の語・部分一致・語が無い入力は、語の先頭を指す `Error` になる（`Failure` ではない）。
    /// Unknown words, partial matches, and missing words yield an `Error` (not a
    /// `Failure`) at the start of the word.
    #[test]
    fn keyword_rejects_others_at_word_start() {
        for input in [
            "portX", "port_x y", "port1", "foo 1", " port", "Port", "", "{",
        ] {
            match keyword::<DeviceKeyword>(input) {
                Err(nom::Err::Error(e)) => assert_eq!(e.input, input),
                other => panic!("{input:?}: {other:?}"),
            }
        }
        assert!(keyword::<OctaveShiftToken>(">>").is_err());
    }

    #[test]
    fn test_non_reserved_identifier() {
        assert_eq!(non_reserved_identifier("bass_a"), Ok(("", "bass_a")));
        assert!(non_reserved_identifier("device").is_err());
        assert!(non_reserved_identifier("clip").is_err());
    }

    #[test]
    fn test_note_name_single() {
        assert_eq!(note_name("c"), Ok(("", NoteName::C)));
        assert_eq!(note_name("a"), Ok(("", NoteName::A)));
        assert_eq!(note_name("b"), Ok(("", NoteName::B)));
    }

    #[test]
    fn test_note_name_sharp() {
        assert_eq!(note_name("c#"), Ok(("", NoteName::Cs)));
        assert_eq!(note_name("f#"), Ok(("", NoteName::Fs)));
    }

    #[test]
    fn test_note_name_sharp_s_alias() {
        // `s` 形式はシャープの別名 / The `s` form is an alias for sharps
        assert_eq!(note_name("cs"), Ok(("", NoteName::Cs)));
        assert_eq!(note_name("ds"), Ok(("", NoteName::Ds)));
        assert_eq!(note_name("fs"), Ok(("", NoteName::Fs)));
        assert_eq!(note_name("gs"), Ok(("", NoteName::Gs)));
        assert_eq!(note_name("as"), Ok(("", NoteName::As)));
    }

    #[test]
    fn test_note_name_s_alias_with_remaining() {
        assert_eq!(note_name("cs:3"), Ok((":3", NoteName::Cs)));
        assert_eq!(note_name("as_minor"), Ok(("_minor", NoteName::As)));
    }

    #[test]
    fn test_note_name_s_alias_does_not_affect_naturals_or_flats() {
        // es / bs は別名ではない（e# / b# は存在しない）
        // es / bs are not aliases (there is no e# / b#)
        assert_eq!(note_name("es"), Ok(("s", NoteName::E)));
        assert_eq!(note_name("bs"), Ok(("s", NoteName::B)));
        assert_eq!(note_name("b_major"), Ok(("_major", NoteName::B)));
    }

    #[test]
    fn test_note_name_flat() {
        assert_eq!(note_name("eb"), Ok(("", NoteName::Eb)));
        assert_eq!(note_name("bb"), Ok(("", NoteName::Bb)));
        assert_eq!(note_name("db"), Ok(("", NoteName::Db)));
    }

    #[test]
    fn test_note_name_with_remaining() {
        assert_eq!(note_name("c:3:8"), Ok((":3:8", NoteName::C)));
        assert_eq!(note_name("eb:5"), Ok((":5", NoteName::Eb)));
    }

    #[test]
    fn test_octave() {
        assert_eq!(octave("0"), Ok(("", Octave(0))));
        assert_eq!(octave("4"), Ok(("", Octave(4))));
        assert_eq!(octave("9"), Ok(("", Octave(9))));
    }

    #[test]
    fn test_duration_simple() {
        assert_eq!(duration("1"), Ok(("", Duration::Whole)));
        assert_eq!(duration("2"), Ok(("", Duration::Half)));
        assert_eq!(duration("4"), Ok(("", Duration::Quarter)));
        assert_eq!(duration("8"), Ok(("", Duration::Eighth)));
        assert_eq!(duration("16"), Ok(("", Duration::Sixteenth)));
    }

    #[test]
    fn test_duration_dotted() {
        assert_eq!(
            duration("4."),
            Ok(("", Duration::Dotted(DottedInner::Quarter)))
        );
        assert_eq!(
            duration("8."),
            Ok(("", Duration::Dotted(DottedInner::Eighth)))
        );
    }

    #[test]
    fn test_parse_u32() {
        assert_eq!(parse_u32("120"), Ok(("", 120)));
        assert_eq!(parse_u32("16rest"), Ok(("rest", 16)));
    }

    #[test]
    fn test_quoted_string() {
        assert_eq!(quoted_string("\"Mutant Brain\""), Ok(("", "Mutant Brain")));
        assert_eq!(quoted_string("\"volca keys\""), Ok(("", "volca keys")));
    }

    #[test]
    fn test_unquoted_value() {
        assert_eq!(unquoted_value("Mutant Brain\n}"), Ok(("}", "Mutant Brain")));
        assert_eq!(unquoted_value("IAC Bus 1 }"), Ok(("}", "IAC Bus 1")));
        assert_eq!(unquoted_value("  volca keys  \n}"), Ok(("}", "volca keys")));
    }

    #[test]
    fn test_unquoted_value_empty_fails() {
        assert!(unquoted_value("}").is_err());
        assert!(unquoted_value("  \n}").is_err());
    }

    #[test]
    fn test_is_reserved() {
        assert!(is_reserved("device"));
        assert!(is_reserved("clip"));
        assert!(is_reserved("pause"));
        assert!(is_reserved("resume"));
        assert!(!is_reserved("bass"));
        assert!(!is_reserved("tr808"));
    }

    /// 予約語が期待する 33 語と過不足なく一致し、重複も無い。
    /// 期待値の重複は意図したもの（定義とは独立に書いたスナップショット）。
    /// The reserved words are exactly the expected 33, without duplicates.
    /// The list is duplicated on purpose: a snapshot independent of the definition.
    #[test]
    fn reserved_keywords_are_exactly_the_expected_33() {
        let mut expected = [
            "device",
            "instrument",
            "kit",
            "clip",
            "scene",
            "session",
            "include",
            "tempo",
            "play",
            "stop",
            "pause",
            "resume",
            "mute",
            "unmute",
            "var",
            "port",
            "channel",
            "note",
            "gate_normal",
            "gate_staccato",
            "velocity_normal",
            "velocity_accent",
            "velocity_ghost",
            "cc",
            "use",
            "resolution",
            "arp",
            "bars",
            "time",
            "scale",
            "repeat",
            "loop",
            "transport",
        ];
        expected.sort_unstable();
        let mut actual: Vec<&str> = reserved_keywords().to_vec();
        actual.sort_unstable();
        assert_eq!(actual, expected);
        assert!(expected.iter().all(|w| is_reserved(w)));
    }

    /// 予約していないキーワード（値の語彙、記号）は予約語と判定しない。
    /// Keywords that are not reserved (values, symbols) are reported as such.
    #[test]
    fn non_reserved_keywords_are_not_reserved() {
        for word in [
            "up", "down", "updown", "random", "major", "true", "false", ">>",
        ] {
            assert!(!is_reserved(word), "{word}");
        }
    }

    /// 前方一致で読み、残りは消費しない。最長の綴りを選び、不一致なら先頭で失敗する。
    /// Reads by prefix, leaves the rest, prefers the longest spelling, and fails
    /// at the start of the input when nothing matches.
    #[test]
    fn keyword_prefix_reads_longest_match() {
        use crate::ast::clip_arpeggio::ArpeggioDirection;
        use crate::ast::playback::RepeatKeyword;

        assert_eq!(
            keyword_prefix("repeatx 3"),
            Ok(("x 3", RepeatKeyword::Repeat))
        );
        assert_eq!(
            keyword_prefix("updown,8"),
            Ok((",8", ArpeggioDirection::UpDown))
        );
        assert_eq!(keyword_prefix("up"), Ok(("", ArpeggioDirection::Up)));
        assert_eq!(
            keyword_prefix::<RepeatKeyword>("rep"),
            Err(nom::Err::Error(nom::error::Error::new(
                "rep",
                nom::error::ErrorKind::Tag
            )))
        );
    }

    #[test]
    fn test_path_string() {
        assert_eq!(path_string("./setup.cvg\n"), Ok(("\n", "./setup.cvg")));
        assert_eq!(path_string("./setup.cvg  \n"), Ok(("\n", "./setup.cvg")));
        assert_eq!(
            path_string("path/to/file.cvg"),
            Ok(("", "path/to/file.cvg"))
        );
    }

    #[test]
    fn test_path_string_empty_fails() {
        assert!(path_string("").is_err());
        assert!(path_string("\n").is_err());
    }

    #[test]
    fn test_block_comment_simple() {
        assert_eq!(ws("/* comment */rest"), Ok(("rest", ())));
    }

    #[test]
    fn test_block_comment_multiline() {
        assert_eq!(ws("/* line1\nline2\nline3 */rest"), Ok(("rest", ())));
    }

    #[test]
    fn test_block_comment_nested() {
        assert_eq!(ws("/* outer /* inner */ outer */rest"), Ok(("rest", ())));
    }

    #[test]
    fn test_block_comment_deeply_nested() {
        assert_eq!(ws("/* a /* b /* c */ b */ a */rest"), Ok(("rest", ())));
    }

    #[test]
    fn test_block_comment_with_whitespace() {
        assert_eq!(ws("  /* comment */  rest"), Ok(("rest", ())));
    }

    #[test]
    fn test_block_comment_unclosed_fails() {
        // Unclosed block comment should fail, leaving input unconsumed
        assert_eq!(ws("/* unclosed"), Ok(("/* unclosed", ())));
    }

    #[test]
    fn test_block_comment_with_line_comment_inside() {
        assert_eq!(ws("/* contains // line comment */rest"), Ok(("rest", ())));
    }

    #[test]
    fn test_mixed_line_and_block_comments() {
        assert_eq!(ws("// line\n/* block */rest"), Ok(("rest", ())));
    }

    #[test]
    fn test_parse_u8_or_identifier_number() {
        let (rest, result) = parse_u8_or_identifier("42 rest").unwrap();
        assert_eq!(result, Either::Left(42));
        assert_eq!(rest, " rest");
    }

    #[test]
    fn test_parse_u8_or_identifier_ident() {
        let (rest, result) = parse_u8_or_identifier("bass_ch rest").unwrap();
        assert_eq!(result, Either::Right("bass_ch"));
        assert_eq!(rest, " rest");
    }

    /// 構文ドキュメントの例文がパーサで最後まで解析できる
    /// Every syntax-doc example parses fully.
    #[test]
    fn docs_examples_parse() {
        assert!(!DOCS.is_empty());
        crate::parser::assert_docs_parse(DOCS);
    }

    /// 1 以上の音価はそのまま読める。
    /// Note values of 1 or more are read as they are.
    #[test]
    fn note_value_accepts_one_or_more() {
        for (input, rest, expected) in [("1", "", 1), ("4.", ".", 4), ("16 c", " c", 16)] {
            assert_eq!(parse_note_value(input), Ok((rest, expected)), "{input}");
        }
    }

    /// 0 と桁あふれは、数字の先頭を指す `Failure` になる。
    /// Zero and overflow are a `Failure` located at the number.
    #[test]
    fn note_value_rejects_zero_and_overflow_at_number() {
        for input in ["0", "00", "0. c", "99999"] {
            match parse_note_value(input) {
                Err(nom::Err::Failure(e)) => assert_eq!(e.input, input),
                other => panic!("{input}: {other:?}"),
            }
        }
    }

    /// 数字が無い入力は、別の構文を試せるように `Error` のままにする。
    /// Input without digits stays an `Error` so that other syntax can be tried.
    #[test]
    fn note_value_without_digits_is_recoverable() {
        for input in ["", "c", ".4"] {
            assert!(
                matches!(parse_note_value(input), Err(nom::Err::Error(_))),
                "{input}"
            );
        }
    }
}
