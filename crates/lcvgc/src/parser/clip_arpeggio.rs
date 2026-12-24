use nom::error::{Error, ErrorKind};
use nom::{Err, IResult};

use crate::ast::clip_arpeggio::{Arpeggio, ArpeggioDirection, PitchedClipKeyword};
use crate::ast::doc::{ExampleRender, SyntaxDoc};
use crate::parser::common::{keyword, parse_u16};

/// 先頭の空白文字を除去する。
/// Trim leading whitespace.
fn ws(input: &str) -> &str {
    input.trim_start()
}

/// アルペジオ指定 `arp(方向:音価)` をパースする。
///
/// `arp(` まで読めたらアルペジオと確定し、以降の誤りは `Failure` にする。`arp` の
/// `a` を音名として読み直す誤解釈を防ぐため、失敗位置は `arp` の先頭を指す。
///
/// Parse an arpeggio specification `arp(direction:step)`.
///
/// Once `arp(` is read the input is committed to being an arpeggio, so later
/// mistakes are a `Failure` located at `arp`. This keeps the `a` of `arp` from
/// being re-read as a note name.
///
/// # Arguments
/// * `input` - 和音の直後（空白は除去済み） / Input right after a chord, whitespace trimmed
///
/// # Returns
/// 残りの入力とアルペジオ設定。`arp(` で始まらなければ入力を消費せず `None`
/// The remaining input and the settings, or `None` without consuming anything
/// when the input does not start with `arp(`
///
/// # Errors
/// 括弧の中が `方向:音価` でない場合、`arp` の先頭を指す `nom::Err::Failure`
/// `nom::Err::Failure` at `arp` when the parentheses do not hold `direction:step`
pub fn parse_arpeggio(input: &str) -> IResult<&str, Option<Arpeggio>> {
    let Some(args) = strip_arpeggio_open(input) else {
        return Ok((input, None));
    };
    match parse_arguments(args) {
        Some((rest, arpeggio)) => Ok((rest, Some(arpeggio))),
        None => Err(Err::Failure(Error::new(input, ErrorKind::Verify))),
    }
}

/// 入力の先頭の語が `arp` かどうかを返す。
/// Whether the first word of the input is exactly `arp`.
pub fn starts_with_arp_keyword(input: &str) -> bool {
    keyword::<PitchedClipKeyword>(input).is_ok()
}

/// `arp` と `(` を読み、括弧の中から始まる入力を返す。
/// Read `arp` and `(`, returning the input that starts inside the parentheses.
fn strip_arpeggio_open(input: &str) -> Option<&str> {
    let (rest, PitchedClipKeyword::Arp) = keyword(input).ok()?;
    ws(rest).strip_prefix('(')
}

/// `方向:音価)` をパースする。
/// Parse `direction:step)`.
fn parse_arguments(input: &str) -> Option<(&str, Arpeggio)> {
    let (input, direction) = keyword::<ArpeggioDirection>(ws(input)).ok()?;
    let input = ws(input).strip_prefix(':')?;
    let (input, step, step_dotted) = parse_step(ws(input))?;
    let input = ws(input).strip_prefix(')')?;
    Some((
        input,
        Arpeggio {
            direction,
            step,
            step_dotted,
        },
    ))
}

/// 1音の音価をパースする。直後の `.` は付点。0 は音価にならないので拒否する。
/// Parse a step note value. A `.` right after it makes it dotted; 0 is rejected.
fn parse_step(input: &str) -> Option<(&str, u16, bool)> {
    let (input, step) = parse_u16(input).ok()?;
    if step == 0 {
        return None;
    }
    match input.strip_prefix('.') {
        Some(rest) => Some((rest, step, true)),
        None => Some((input, step, false)),
    }
}

/// この構文の説明と例文（文法チュートリアルの素材。`lsp::tutorial` が集める）
/// Syntax docs for this parser (tutorial material collected by `lsp::tutorial`).
pub const DOCS: &[SyntaxDoc] = &[
    SyntaxDoc {
        id: "clip_arpeggio",
        title_ja: "アルペジオ arp(方向:音価)",
        title_en: "Arpeggio arp(direction:step)",
        desc_ja: &[
            "和音の後に arp(方向:音価) を付けると構成音を順に鳴らす。",
            "方向: up / down / updown / random。音価は 1 音の長さ（16 など）。",
            "和音の長さが埋まるまで繰り返す（updown は両端を重ねない）。",
            "和音は角括弧 [c e g] でもコード名 cm7 でもよい。",
        ],
        desc_en: &[
            "Put arp(direction:step) after a chord to play its notes in turn.",
            "Direction: up / down / updown / random. Step is one note's length.",
            "It loops until the chord's duration is filled (updown: c e g e).",
            "The chord can be a bracket chord [c e g] or a chord name like cm7.",
        ],
        example: "clip arp_demo [bars 1] {\n\tlead [c:4 eb:4 g:4 bb:4]:2 arp(up:16) cm7:4:2 arp(updown:8)\n}",
        render: ExampleRender::Live,
        list: None,
    },
    SyntaxDoc {
        id: "clip_arpeggio.length",
        title_ja: "アルペジオの長さ",
        title_en: "Arpeggio length",
        desc_ja: &[
            "全体の長さは和音の音価。省略すると直前の音価を引き継ぐ。",
            "割り切れないときは和音の長さで打ち切る。付点も使える（arp(up:16.)）。",
            "random は 1 音ごとに抽選し、同じ高さの音は続けて鳴らさない。",
        ],
        desc_en: &[
            "The chord's duration is the total length; omitted, it carries over.",
            "An uneven fit is cut off at the end. Dots work too (arp(up:16.)).",
            "random draws every note and never plays the same pitch twice in a row.",
        ],
        example: "clip arp_length_demo [bars 1] {\n\tlead [c:4 e:4 g:4]:4 arp(up:32) am7 arp(down:16.) dm7:4:2 arp(random:16)\n}",
        render: ExampleRender::Live,
        list: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// 成功するはずの入力をパースし、残りと設定を返す。
    /// Parse input expected to succeed, returning the rest and the settings.
    fn parse_ok(input: &str) -> (&str, Arpeggio) {
        let (rest, arp) = parse_arpeggio(input).unwrap();
        (rest, arp.unwrap())
    }

    /// `Failure` になり、失敗位置が入力の先頭（`arp`）を指すことを確かめる。
    /// Assert a `Failure` located at the start of the input (`arp`).
    fn assert_failure(input: &str) {
        match parse_arpeggio(input) {
            Err(Err::Failure(e)) => assert_eq!(e.input, input),
            other => panic!("{input:?}: {other:?}"),
        }
    }

    /// 全ての方向を受け付け、余分な文字の付いた語は拒否する。
    /// Every direction is accepted, and a word with extra characters is rejected.
    #[test]
    fn every_direction_matches_exactly() {
        for direction in ArpeggioDirection::ALL {
            let word = direction.keyword();
            let input = format!("arp({word}:8) c");
            let (rest, arp) = parse_ok(&input);
            assert_eq!(rest, " c");
            assert_eq!(arp.direction, direction);
            assert_eq!((arp.step, arp.step_dotted), (8, false));
            assert_failure(&format!("arp({word}x:8)"));
        }
    }

    /// 音価の直後の `.` は付点になる。
    /// A `.` right after the step makes it dotted.
    #[test]
    fn step_can_be_dotted() {
        let (rest, arp) = parse_ok("arp(up:16.)");
        assert_eq!(rest, "");
        assert_eq!((arp.step, arp.step_dotted), (16, true));
    }

    /// 括弧の内側と `arp` の直後の空白は無視する。
    /// Whitespace inside the parentheses and after `arp` is ignored.
    #[test]
    fn whitespace_is_ignored() {
        for input in ["arp( up : 16 )", "arp (up:16)", "arp(\n up:16\n)"] {
            let (rest, arp) = parse_ok(input);
            assert_eq!(rest, "");
            assert_eq!(arp.direction, ArpeggioDirection::Up);
            assert_eq!(arp.step, 16);
        }
    }

    /// 旧記法・音価の省略・壊れた括弧は、読み飛ばさずエラーにする。
    /// The old syntax, a missing step, and broken parentheses are hard errors.
    #[test]
    fn invalid_arguments_fail_at_the_keyword() {
        for input in [
            "arp(up, 16)",
            "arp(up,16)",
            "arp(up)",
            "arp( down )",
            "arp(up:)",
            "arp(up: )",
            "arp(up:0)",
            "arp(up:99999)",
            "arp(up:16 .)",
            "arp(up:16x)",
            "arp(up:16",
            "arp(up 8)",
            "arp()",
            "arp(foo:8)",
            "arp(:8)",
        ] {
            assert_failure(input);
        }
    }

    /// `arp(` で始まらない入力は消費しない。
    /// Input that does not start with `arp(` is left untouched.
    #[test]
    fn other_input_is_not_consumed() {
        for input in ["", "a:3:8", "arp", "arp c", "arpx(up:8)", "arp_lead c"] {
            assert_eq!(parse_arpeggio(input), Ok((input, None)));
        }
    }

    /// 構文ドキュメントの例文がパーサで最後まで解析できる
    /// Every syntax-doc example parses fully.
    #[test]
    fn docs_examples_parse() {
        assert!(!DOCS.is_empty());
        crate::parser::assert_docs_parse(DOCS);
    }
}
