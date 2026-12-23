use nom::{
    branch::alt,
    bytes::complete::{tag, take_while},
    character::complete::space1,
    combinator::map,
    sequence::preceded,
    IResult,
};

use crate::ast::device::{DeviceDef, DeviceKeyword};
use crate::ast::doc::{ExampleRender, SyntaxDoc};
use crate::ast::TopLevelKeyword;
use crate::parser::common::*;

/// `port <VALUE>` 行の値（行末または `}` まで）を取り出す。
/// port の値は引用符なしで、改行か `}` で終端する。
/// Reads the value of a `port <VALUE>` line (until newline or `}`).
/// The value is unquoted and terminated by a newline or `}`.
fn port_line_value(input: &str) -> IResult<&str, String> {
    let (remaining, taken) = take_while(|c: char| c != '\n' && c != '}')(input)?;
    let trimmed = taken.trim();
    if trimmed.is_empty() {
        return Err(nom::Err::Error(nom::error::Error::new(
            input,
            nom::error::ErrorKind::TakeWhile1,
        )));
    }
    Ok((remaining, trimmed.to_string()))
}

/// `transport <true|false>` 行をパースする。
/// Parse a `transport <true|false>` line.
fn parse_transport_value(input: &str) -> IResult<&str, bool> {
    alt((map(tag("true"), |_| true), map(tag("false"), |_| false)))(input)
}

/// device ブロック内の単一行（`port ...` または `transport ...`）のパース結果。
/// Parsed form of a single entry (either `port` or `transport`) inside a device block.
enum DeviceEntry {
    Port(String),
    Transport(bool),
}

/// device ブロック内の単一行（`port ...` または `transport ...`）をパースする。
/// `port` / `transport` の**順序は任意**で、いずれも最大 1 回まで指定できる。
///
/// 失敗位置（`portX` なら `X`、`transport maybe` なら行の先頭）が診断に出るため、
/// 語読みの `keyword()` ではなく前方一致の `keyword_prefix()` で分岐する。
///
/// Parse a single entry (either `port` or `transport`) inside a device block.
/// Order is arbitrary; each key may appear at most once.
///
/// The failure position (`X` for `portX`, the start of the line for `transport maybe`)
/// shows up in diagnostics, so this dispatches with the prefix-matching
/// `keyword_prefix()` rather than the word-reading `keyword()`.
fn parse_device_entry(input: &str) -> IResult<&str, DeviceEntry> {
    let (rest, kind) = keyword_prefix::<DeviceKeyword>(input)?;
    match kind {
        DeviceKeyword::Transport => preceded(space1, parse_transport_value)(rest)
            .map(|(rest, v)| (rest, DeviceEntry::Transport(v)))
            // 値の誤りは行の先頭を指す
            // An invalid value is reported at the start of the line
            .map_err(|_: nom::Err<nom::error::Error<&str>>| {
                nom::Err::Error(nom::error::Error::new(input, nom::error::ErrorKind::Tag))
            }),
        DeviceKeyword::Port => map(preceded(space1, port_line_value), DeviceEntry::Port)(rest),
    }
}

/// デバイスブロックをパースする: `device NAME { port PORT_STRING [transport BOOL] }`
/// Parse a device block: `device NAME { port PORT_STRING [transport BOOL] }`
///
/// * `port` は必須。
/// * `transport` は省略可（省略時 `true`）。`true` または `false` のいずれか。
/// * `port` の値は改行または `}` で終端し、前後の空白は trim される。
///
/// * `port` is required.
/// * `transport` is optional and defaults to `true`; must be `true` or `false`.
/// * The `port` value terminates at a newline or `}`, with surrounding whitespace trimmed.
pub fn parse_device(input: &str) -> IResult<&str, DeviceDef> {
    let (input, _) = ws(input)?;
    let (input, _) = tag(TopLevelKeyword::Device.keyword())(input)?;
    let (input, _) = ws(input)?;
    let (input, name) = identifier(input)?;
    let (input, _) = ws(input)?;
    let (input, _) = tag("{")(input)?;
    let (input, _) = ws(input)?;

    let mut input_cursor = input;
    let mut port: Option<String> = None;
    let mut transport: Option<bool> = None;

    loop {
        // `}` に遭遇したらブロック終端
        if let Ok((rest, _)) = tag::<&str, &str, nom::error::Error<&str>>("}")(input_cursor) {
            input_cursor = rest;
            break;
        }
        let (next, entry) = parse_device_entry(input_cursor)?;
        match entry {
            DeviceEntry::Port(v) => {
                if port.is_some() {
                    return Err(nom::Err::Error(nom::error::Error::new(
                        input_cursor,
                        nom::error::ErrorKind::Many1,
                    )));
                }
                port = Some(v);
            }
            DeviceEntry::Transport(b) => {
                if transport.is_some() {
                    return Err(nom::Err::Error(nom::error::Error::new(
                        input_cursor,
                        nom::error::ErrorKind::Many1,
                    )));
                }
                transport = Some(b);
            }
        }
        let (next, _) = ws(next)?;
        input_cursor = next;
    }

    let port = port.ok_or_else(|| {
        nom::Err::Error(nom::error::Error::new(input, nom::error::ErrorKind::Tag))
    })?;

    Ok((
        input_cursor,
        DeviceDef {
            name: name.to_string(),
            port,
            transport: transport.unwrap_or(true),
        },
    ))
}

/// この構文の説明と例文（文法チュートリアルの素材。`lsp::tutorial` が集める）
/// Syntax docs for this parser (tutorial material collected by `lsp::tutorial`).
pub const DOCS: &[SyntaxDoc] = &[
    SyntaxDoc {
        id: "device",
        title_ja: "デバイス定義 (device)",
        title_en: "Device definition (device)",
        desc_ja: &[
            "MIDI 出力ポートに名前を付ける。記法: device 名前 { port ポート名 }",
            "ポート名は引用符なしで、行末または } までがポート名になる。",
            "port の行末にはコメントを書かないこと（ポート名に含まれてしまう）。",
        ],
        desc_en: &[
            "Names a MIDI output port. Syntax: device NAME { port PORT_NAME }",
            "The port name is unquoted and runs to the end of the line or `}`.",
            "Do not put a comment after `port` (it becomes part of the name).",
        ],
        example: "device my_synth {\n\tport IAC Driver\n}",
        render: ExampleRender::Live,
        list: None,
    },
    SyntaxDoc {
        id: "device.transport",
        title_ja: "Start/Stop の送出 (transport)",
        title_en: "Sending Start/Stop (transport)",
        desc_ja: &[
            "transport true|false で、play/stop 時に MIDI Start/Stop を送るか決める。",
            "省略時は true。port と transport の順序は自由（各 1 回まで）。",
        ],
        desc_en: &[
            "transport true|false: whether play/stop sends MIDI Start/Stop.",
            "Defaults to true. port and transport may come in any order (once each).",
        ],
        example: "device monitor_synth {\n\tport USB MIDI\n\ttransport false\n}",
        render: ExampleRender::Commented,
        list: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    /// 構文ドキュメントの例文がパーサで最後まで解析できる
    /// Every syntax-doc example parses fully.
    #[test]
    fn docs_examples_parse() {
        assert!(!DOCS.is_empty());
        crate::parser::assert_docs_parse(DOCS);
    }

    #[test]
    fn test_parse_device_basic() {
        let input = "device mutant_brain {\n  port Mutant Brain\n}";
        let result = parse_device(input);
        assert_eq!(
            result,
            Ok((
                "",
                DeviceDef {
                    name: "mutant_brain".to_string(),
                    port: "Mutant Brain".to_string(),
                    transport: true,
                }
            ))
        );
    }

    #[test]
    fn test_parse_device_space_in_port() {
        let input = "device volca_keys {\n  port volca keys\n}";
        let result = parse_device(input);
        assert_eq!(
            result,
            Ok((
                "",
                DeviceDef {
                    name: "volca_keys".to_string(),
                    port: "volca keys".to_string(),
                    transport: true,
                }
            ))
        );
    }

    #[test]
    fn test_parse_device_single_word_port() {
        let input = "device mb {\n  port IAC\n}";
        let result = parse_device(input);
        assert_eq!(
            result,
            Ok((
                "",
                DeviceDef {
                    name: "mb".to_string(),
                    port: "IAC".to_string(),
                    transport: true,
                }
            ))
        );
    }

    #[test]
    fn test_parse_device_multiple_independent() {
        let input1 = "device mutant_brain {\n  port Mutant Brain\n}";
        let input2 = "device volca_keys {\n  port volca keys\n}";

        let result1 = parse_device(input1);
        let result2 = parse_device(input2);

        assert!(result1.is_ok());
        assert!(result2.is_ok());

        assert_eq!(result1.unwrap().1.name, "mutant_brain");
        assert_eq!(result2.unwrap().1.name, "volca_keys");
    }

    #[test]
    fn test_parse_device_transport_true() {
        let input = "device mb {\n  port IAC\n  transport true\n}";
        let result = parse_device(input);
        assert_eq!(
            result,
            Ok((
                "",
                DeviceDef {
                    name: "mb".to_string(),
                    port: "IAC".to_string(),
                    transport: true,
                }
            ))
        );
    }

    #[test]
    fn test_parse_device_transport_false() {
        let input = "device mb {\n  port IAC\n  transport false\n}";
        let result = parse_device(input);
        assert_eq!(
            result,
            Ok((
                "",
                DeviceDef {
                    name: "mb".to_string(),
                    port: "IAC".to_string(),
                    transport: false,
                }
            ))
        );
    }

    #[test]
    fn test_parse_device_transport_before_port() {
        let input = "device mb {\n  transport false\n  port IAC\n}";
        let result = parse_device(input);
        assert_eq!(
            result,
            Ok((
                "",
                DeviceDef {
                    name: "mb".to_string(),
                    port: "IAC".to_string(),
                    transport: false,
                }
            ))
        );
    }

    #[test]
    fn test_parse_device_transport_invalid_value() {
        let input = "device mb {\n  port IAC\n  transport yes\n}";
        let result = parse_device(input);
        assert!(result.is_err(), "invalid transport value must fail");
    }

    #[test]
    fn test_parse_device_missing_port() {
        let input = "device mb {\n  transport true\n}";
        let result = parse_device(input);
        assert!(result.is_err(), "missing port must fail");
    }

    #[test]
    fn test_parse_device_space_port_then_transport() {
        let input = "device mb {\n  port Mutant Brain\n  transport false\n}";
        let result = parse_device(input);
        assert_eq!(
            result,
            Ok((
                "",
                DeviceDef {
                    name: "mb".to_string(),
                    port: "Mutant Brain".to_string(),
                    transport: false,
                }
            ))
        );
    }
}
