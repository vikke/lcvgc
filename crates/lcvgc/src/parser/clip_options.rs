use nom::branch::alt;
use nom::bytes::complete::tag;
use nom::character::complete::char;
use nom::IResult;

use crate::ast::clip_options::{ClipOptionKeyword, ClipOptions, OctaveShiftToken};
use crate::ast::doc::{ExampleRender, SyntaxDoc};
use crate::parser::common::{parse_u32, parse_u8, ws, ws1};
use crate::parser::scale::scale_token;

/// `[bars N]` 形式の小節数指定をパースする。
///
/// Parse `[bars N]` option.
fn parse_bars_option(input: &str) -> IResult<&str, ClipOptions> {
    let (input, _) = char('[')(input)?;
    let (input, _) = ws(input)?;
    let (input, _) = tag(ClipOptionKeyword::Bars.keyword())(input)?;
    let (input, _) = ws1(input)?;
    let (input, n) = parse_u32(input)?;
    let (input, _) = ws(input)?;
    let (input, _) = char(']')(input)?;
    Ok((
        input,
        ClipOptions {
            bars: Some(n),
            ..Default::default()
        },
    ))
}

/// `[time N/N]` 形式の拍子指定をパースする。
///
/// Parse `[time N/N]` option.
fn parse_time_option(input: &str) -> IResult<&str, ClipOptions> {
    let (input, _) = char('[')(input)?;
    let (input, _) = ws(input)?;
    let (input, _) = tag(ClipOptionKeyword::Time.keyword())(input)?;
    let (input, _) = ws1(input)?;
    let (input, num) = parse_u8(input)?;
    let (input, _) = char('/')(input)?;
    let (input, den) = parse_u8(input)?;
    let (input, _) = ws(input)?;
    let (input, _) = char(']')(input)?;
    Ok((
        input,
        ClipOptions {
            time_sig: Some((num, den)),
            ..Default::default()
        },
    ))
}

/// `[scale ROOT_TYPE]` 形式のスケール指定をパースする（例: `[scale c_minor]`）。
///
/// Parse `[scale ROOT_TYPE]` option (e.g. `[scale c_minor]`).
fn parse_scale_option(input: &str) -> IResult<&str, ClipOptions> {
    let (input, _) = char('[')(input)?;
    let (input, _) = ws(input)?;
    let (input, _) = tag(ClipOptionKeyword::Scale.keyword())(input)?;
    let (input, _) = ws1(input)?;
    let (input, scale) = scale_token(input)?;
    let (input, _) = ws(input)?;
    let (input, _) = char(']')(input)?;
    Ok((
        input,
        ClipOptions {
            scale: Some(scale),
            ..Default::default()
        },
    ))
}

/// 先頭のオクターブシフト記号を 1 つ読む。後続の空白は消費しない。
///
/// Reads one leading octave-shift symbol. Trailing whitespace is not consumed.
///
/// # Arguments
/// * `input` - 入力 / Input
///
/// # Returns
/// (残り入力, 記号)。先頭が記号でなければ `None`
/// (remaining input, symbol), or `None` if the input does not start with one
fn octave_shift_token(input: &str) -> Option<(&str, OctaveShiftToken)> {
    OctaveShiftToken::ALL
        .into_iter()
        .find_map(|token| Some((input.strip_prefix(token.keyword())?, token)))
}

/// `[>>]` / `[<<]` 形式のオクターブシフト指定をパースする。
/// 括弧内には `>>`（+1 オクターブ）と `<<`（-1 オクターブ）を空白区切りで
/// 1 個以上並べられ、それらの合計がシフト量となる（例: `[>> >>]` で +2、
/// `[>> <<]` で ±0）。
///
/// Parse a `[>>]` / `[<<]` octave-shift option. The bracket holds one or more
/// `>>` (+1 octave) / `<<` (-1 octave) tokens separated by whitespace; their
/// sum is the shift amount (e.g. `[>> >>]` is +2, `[>> <<]` is 0).
fn parse_octave_shift_option(input: &str) -> IResult<&str, ClipOptions> {
    let (input, _) = char('[')(input)?;
    let (mut input, _) = ws(input)?;

    let mut shift: i32 = 0;
    let mut count = 0usize;
    while let Some((r, token)) = octave_shift_token(input) {
        shift += match token {
            OctaveShiftToken::Up => 1,
            OctaveShiftToken::Down => -1,
        };
        count += 1;
        let (r, _) = ws(r)?;
        input = r;
    }

    // `>>` / `<<` が 1 つも無い `[]` はこのオプションとして扱わない。
    // An empty bracket with no `>>` / `<<` is not an octave-shift option.
    if count == 0 {
        return Err(nom::Err::Error(nom::error::Error::new(
            input,
            nom::error::ErrorKind::Tag,
        )));
    }

    let (input, _) = char(']')(input)?;
    Ok((
        input,
        ClipOptions {
            // シフト量は i8 に収める。極端な多重指定は飽和させる。
            // Clamp the accumulated shift into i8; saturate on extreme repeats.
            octave_shift: shift.clamp(i8::MIN as i32, i8::MAX as i32) as i8,
            ..Default::default()
        },
    ))
}

/// 単一のクリップオプション括弧をパースする。
///
/// Parse a single clip option bracket.
fn parse_single_option(input: &str) -> IResult<&str, ClipOptions> {
    alt((
        parse_bars_option,
        parse_time_option,
        parse_scale_option,
        parse_octave_shift_option,
    ))(input)
}

/// 2つの `ClipOptions` をマージする。`other` に設定されたフィールドが優先される。
///
/// Merge two `ClipOptions`, with `other` overriding fields set in it.
fn merge(base: ClipOptions, other: ClipOptions) -> ClipOptions {
    ClipOptions {
        bars: other.bars.or(base.bars),
        time_sig: other.time_sig.or(base.time_sig),
        scale: other.scale.or(base.scale),
        // オクターブシフトは括弧をまたいで合算する（`[>>] [>>]` で +2）。
        // Octave shifts accumulate across brackets (`[>>] [>>]` is +2).
        octave_shift: base.octave_shift.saturating_add(other.octave_shift),
    }
}

/// `[bars 1] [time 3/4] [scale c_minor]` のようなクリップオプションを
/// 0個以上パースする。オプションは任意の順序で指定可能。
///
/// Parse zero or more clip options like `[bars 1] [time 3/4] [scale c_minor]`.
/// Options can appear in any order.
pub fn parse_clip_options(input: &str) -> IResult<&str, ClipOptions> {
    let mut result = ClipOptions::default();
    let mut remaining = input;

    loop {
        let (r, _) = ws(remaining)?;
        remaining = r;
        match parse_single_option(remaining) {
            Ok((r, opt)) => {
                result = merge(result, opt);
                remaining = r;
            }
            Err(_) => break,
        }
    }

    Ok((remaining, result))
}

/// この構文の説明と例文（文法チュートリアルの素材。`lsp::tutorial` が集める）
/// Syntax docs for this parser (tutorial material collected by `lsp::tutorial`).
pub const DOCS: &[SyntaxDoc] = &[
    SyntaxDoc {
        id: "clip_options.bars",
        title_ja: "clip の長さ [bars N]",
        title_en: "Clip length [bars N]",
        desc_ja: &[
            "記法: clip 名前 [bars N] { ... }",
            "N 小節の長さでループする。足りない分は休符で埋める。",
            "あふれた分は切り捨て（警告のみ）。省略すると音符の合計長でループ。",
        ],
        desc_en: &[
            "Syntax: clip NAME [bars N] { ... }",
            "Loops over N bars. A shortfall is padded with rests.",
            "Overflow is cut off (warning only). Omit it to loop over the total length.",
        ],
        example: "clip bars_demo [bars 1] {\n\tbass c:3:8 c:3:8 eb:3:8 f:3:8 g:3:2\n}",
        render: ExampleRender::Live,
        list: None,
    },
    SyntaxDoc {
        id: "clip_options.time",
        title_ja: "拍子 [time N/M]",
        title_en: "Time signature [time N/M]",
        desc_ja: &[
            "記法: [time 拍子の分子/分母]（例: [time 3/4]）",
            "clip ごとに拍子を指定する。省略すると 4/4。",
        ],
        desc_en: &[
            "Syntax: [time NUMERATOR/DENOMINATOR] (e.g. [time 3/4])",
            "Sets the time signature per clip. Defaults to 4/4.",
        ],
        example: "clip time_demo [bars 2] [time 3/4] {\n\tbass c:3:4 e:3:4 g:3:4\n\tbass f:3:4 a:3:4 c:4:4\n}",
        render: ExampleRender::Live,
        list: None,
    },
    SyntaxDoc {
        id: "clip_options.scale",
        title_ja: "clip のスケール [scale 根音_種類]",
        title_en: "Clip scale [scale ROOT_TYPE]",
        desc_ja: &[
            "記法: [scale 根音_種類]（例: [scale c_minor]）",
            "LSP 補完がこのスケールの構成音やダイアトニックコードを出す。",
            "再生には影響しない。省略するとグローバルの scale が使われる。",
        ],
        desc_en: &[
            "Syntax: [scale ROOT_TYPE] (e.g. [scale c_minor])",
            "LSP completion offers this scale's notes and diatonic chords.",
            "It does not affect playback. If omitted, the global scale is used.",
        ],
        example: "clip scale_demo [bars 1] [scale c_minor] {\n\tbass c:3:4 eb:3:4 g:3:4 bb:3:4\n}",
        render: ExampleRender::Live,
        list: None,
    },
    SyntaxDoc {
        id: "clip_options.octave_shift",
        title_ja: "オクターブシフト [>>] / [<<]",
        title_en: "Octave shift [>>] / [<<]",
        desc_ja: &[
            "[>>] で clip 全体を 1 オクターブ上げ、[<<] で 1 オクターブ下げる。",
            "[>> >>] のように並べると合算される（この例は +2）。",
            "他のオプションと任意の順序で併記できる。ドラム clip には効かない。",
        ],
        desc_en: &[
            "[>>] shifts the whole clip up an octave, [<<] shifts it down.",
            "Repeated tokens add up ([>> >>] is +2 octaves).",
            "Combine with other options in any order. No effect on drum clips.",
        ],
        example: "clip shift_demo [bars 1] [<<] {\n\tbass c:3:4 e:3:4 g:3:2\n}",
        render: ExampleRender::Live,
        list: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::scale::{ScaleDef, ScaleType};
    use crate::domain::pitch::NoteName;

    #[test]
    fn test_bars_only() {
        let (rest, opts) = parse_clip_options("[bars 1]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(opts.bars, Some(1));
        assert_eq!(opts.time_sig, None);
        assert_eq!(opts.scale, None);
    }

    #[test]
    fn test_time_only() {
        let (rest, opts) = parse_clip_options("[time 3/4]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(opts.time_sig, Some((3, 4)));
        assert_eq!(opts.bars, None);
    }

    #[test]
    fn test_scale_only() {
        let (rest, opts) = parse_clip_options("[scale c_minor]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(
            opts.scale,
            Some(ScaleDef {
                root: NoteName::C,
                scale_type: ScaleType::Minor,
            })
        );
    }

    #[test]
    fn test_scale_option_s_alias_root() {
        let (_, opts) = parse_clip_options("[scale fs_mixolydian]").unwrap();
        assert_eq!(
            opts.scale,
            Some(ScaleDef {
                root: NoteName::Fs,
                scale_type: ScaleType::Mixolydian,
            })
        );
    }

    #[test]
    fn test_scale_option_old_space_separated_is_error() {
        // 旧形式は scale オプションとして解釈されず、`]` まで消費されない
        // The old form is not parsed as a scale option, so `]` is not consumed
        let result = parse_clip_options("[scale c minor]");
        assert!(!matches!(result, Ok(("", _))), "unexpected: {:?}", result);
    }

    #[test]
    fn test_bars_and_scale() {
        let (rest, opts) = parse_clip_options("[bars 4] [scale c_minor]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(opts.bars, Some(4));
        assert_eq!(
            opts.scale,
            Some(ScaleDef {
                root: NoteName::C,
                scale_type: ScaleType::Minor,
            })
        );
    }

    #[test]
    fn test_full_options() {
        let (rest, opts) = parse_clip_options("[bars 2] [time 3/4] [scale d_dorian]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(opts.bars, Some(2));
        assert_eq!(opts.time_sig, Some((3, 4)));
        assert_eq!(
            opts.scale,
            Some(ScaleDef {
                root: NoteName::D,
                scale_type: ScaleType::Dorian,
            })
        );
    }

    #[test]
    fn test_no_options() {
        let (rest, opts) = parse_clip_options("").unwrap();
        assert_eq!(rest, "");
        assert_eq!(opts, ClipOptions::default());
    }

    #[test]
    fn test_reversed_order() {
        let (rest, opts) = parse_clip_options("[scale c_minor] [bars 2]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(opts.bars, Some(2));
        assert_eq!(
            opts.scale,
            Some(ScaleDef {
                root: NoteName::C,
                scale_type: ScaleType::Minor,
            })
        );
    }

    #[test]
    fn test_stops_at_non_option() {
        let (rest, opts) = parse_clip_options("[bars 2] { }").unwrap();
        assert_eq!(rest, "{ }");
        assert_eq!(opts.bars, Some(2));
    }

    #[test]
    fn test_octave_shift_up() {
        let (rest, opts) = parse_clip_options("[>>]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(opts.octave_shift, 1);
    }

    #[test]
    fn test_octave_shift_down() {
        let (rest, opts) = parse_clip_options("[<<]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(opts.octave_shift, -1);
    }

    #[test]
    fn test_octave_shift_up_two() {
        let (rest, opts) = parse_clip_options("[>> >>]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(opts.octave_shift, 2);
    }

    #[test]
    fn test_octave_shift_mixed_cancels() {
        let (rest, opts) = parse_clip_options("[>> <<]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(opts.octave_shift, 0);
    }

    #[test]
    fn test_octave_shift_mixed_nets_up() {
        let (rest, opts) = parse_clip_options("[>> >> <<]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(opts.octave_shift, 1);
    }

    #[test]
    fn test_octave_shift_with_other_options() {
        let (rest, opts) = parse_clip_options("[bars 2] [>>] [scale c_minor]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(opts.bars, Some(2));
        assert_eq!(opts.octave_shift, 1);
        assert_eq!(
            opts.scale,
            Some(ScaleDef {
                root: NoteName::C,
                scale_type: ScaleType::Minor,
            })
        );
    }

    #[test]
    fn test_octave_shift_separate_brackets_accumulate() {
        let (rest, opts) = parse_clip_options("[>>] [>>]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(opts.octave_shift, 2);
    }

    #[test]
    fn test_no_options_octave_shift_default_zero() {
        let (rest, opts) = parse_clip_options("").unwrap();
        assert_eq!(rest, "");
        assert_eq!(opts.octave_shift, 0);
    }

    #[test]
    fn test_octave_shift_stops_at_brace() {
        let (rest, opts) = parse_clip_options("[>>] {").unwrap();
        assert_eq!(rest, "{");
        assert_eq!(opts.octave_shift, 1);
    }

    /// 構文ドキュメントの例文がパーサで最後まで解析できる
    /// Every syntax-doc example parses fully.
    #[test]
    fn docs_examples_parse() {
        assert!(!DOCS.is_empty());
        crate::parser::assert_docs_parse(DOCS);
    }
}
