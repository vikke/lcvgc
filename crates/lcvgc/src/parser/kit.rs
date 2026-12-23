use nom::{
    bytes::complete::tag,
    character::complete::char,
    multi::many1,
    sequence::{delimited, preceded, terminated},
    IResult,
};

use crate::ast::doc::{ExampleRender, SyntaxDoc};
use crate::ast::kit::{KitDef, KitInstrument, KitInstrumentKeyword, KitInstrumentNote, KitKeyword};
use crate::ast::unresolved::UnresolvedKitInstrumentVarRefs;
use crate::ast::TopLevelKeyword;
use crate::domain::channel::MidiChannel;
#[cfg(test)]
use crate::domain::pitch::NoteName;
use crate::parser::common::{
    identifier, note_name, parse_u8, parse_u8_or_identifier, ws, ws1, Either,
};

/// ノート（音名＋オクターブ）をパースする（例: `c2`, `f#2`, `a#2`）。
/// Parse a note: note name + octave (e.g. `c2`, `f#2`, `a#2`).
fn parse_instrument_note(input: &str) -> IResult<&str, KitInstrumentNote> {
    let (input, name) = note_name(input)?;
    let (input, octave) = parse_u8(input)?;
    Ok((input, KitInstrumentNote { name, octave }))
}

/// インストゥルメントの個々のプロパティを表す列挙型。
/// Enum representing a single instrument property parsed from a kit definition.
enum InstrumentProp {
    /// MIDIチャンネル番号
    /// MIDI channel number
    Channel(u8),
    /// 発音するノート（音名＋オクターブ）
    /// Note to trigger (note name + octave)
    Note(KitInstrumentNote),
    /// 通常発音時のゲート値
    /// Gate value for normal articulation
    GateNormal(u8),
    /// スタッカート時のゲート値
    /// Gate value for staccato articulation
    GateStaccato(u8),
    /// channel の変数参照（§6 変数展開）/ Variable reference for channel (§6)
    ChannelRef(String),
    /// gate_normal の変数参照（§6 変数展開）/ Variable reference for gate_normal (§6)
    GateNormalRef(String),
    /// gate_staccato の変数参照（§6 変数展開）/ Variable reference for gate_staccato (§6)
    GateStaccatoRef(String),
    /// 通常ベロシティ（`x` ヒットの既定値）/ Normal velocity (default for the `x` hit)
    VelocityNormal(u8),
    /// velocity_normal の変数参照（§6 変数展開）/ Variable reference for velocity_normal (§6)
    VelocityNormalRef(String),
    /// アクセントベロシティ（`X` ヒットの既定値）/ Accent velocity (default for the `X` hit)
    VelocityAccent(u8),
    /// velocity_accent の変数参照（§6 変数展開）/ Variable reference for velocity_accent (§6)
    VelocityAccentRef(String),
    /// ゴーストベロシティ（`o` ヒットの既定値）/ Ghost velocity (default for the `o` hit)
    VelocityGhost(u8),
    /// velocity_ghost の変数参照（§6 変数展開）/ Variable reference for velocity_ghost (§6)
    VelocityGhostRef(String),
}

/// カンマ区切りのインストゥルメントプロパティを1つパースする。
/// note 以外は数値または識別子（変数参照）を受け付ける。
/// 未知の語の失敗位置は、語とその後の空白を読んだ後になる。
///
/// Parse a single comma-separated instrument property.
/// All but note accept either a numeric value or an identifier (variable reference).
/// An unknown word fails at the position after the word and the following whitespace.
fn parse_instrument_prop(input: &str) -> IResult<&str, InstrumentProp> {
    let (input, key) = identifier(input)?;
    let (input, _) = ws1(input)?;
    match KitInstrumentKeyword::from_keyword(key) {
        Some(KitInstrumentKeyword::Channel) => {
            let (input, v) = parse_u8_or_identifier(input)?;
            match v {
                Either::Left(n) => Ok((input, InstrumentProp::Channel(n))),
                Either::Right(r) => Ok((input, InstrumentProp::ChannelRef(r.to_string()))),
            }
        }
        Some(KitInstrumentKeyword::Note) => {
            let (input, v) = parse_instrument_note(input)?;
            Ok((input, InstrumentProp::Note(v)))
        }
        Some(KitInstrumentKeyword::GateNormal) => {
            let (input, v) = parse_u8_or_identifier(input)?;
            match v {
                Either::Left(n) => Ok((input, InstrumentProp::GateNormal(n))),
                Either::Right(r) => Ok((input, InstrumentProp::GateNormalRef(r.to_string()))),
            }
        }
        Some(KitInstrumentKeyword::GateStaccato) => {
            let (input, v) = parse_u8_or_identifier(input)?;
            match v {
                Either::Left(n) => Ok((input, InstrumentProp::GateStaccato(n))),
                Either::Right(r) => Ok((input, InstrumentProp::GateStaccatoRef(r.to_string()))),
            }
        }
        Some(KitInstrumentKeyword::VelocityNormal) => {
            let (input, v) = parse_u8_or_identifier(input)?;
            match v {
                Either::Left(n) => Ok((input, InstrumentProp::VelocityNormal(n))),
                Either::Right(r) => Ok((input, InstrumentProp::VelocityNormalRef(r.to_string()))),
            }
        }
        Some(KitInstrumentKeyword::VelocityAccent) => {
            let (input, v) = parse_u8_or_identifier(input)?;
            match v {
                Either::Left(n) => Ok((input, InstrumentProp::VelocityAccent(n))),
                Either::Right(r) => Ok((input, InstrumentProp::VelocityAccentRef(r.to_string()))),
            }
        }
        Some(KitInstrumentKeyword::VelocityGhost) => {
            let (input, v) = parse_u8_or_identifier(input)?;
            match v {
                Either::Left(n) => Ok((input, InstrumentProp::VelocityGhost(n))),
                Either::Right(r) => Ok((input, InstrumentProp::VelocityGhostRef(r.to_string()))),
            }
        }
        None => Err(nom::Err::Error(nom::error::Error::new(
            input,
            nom::error::ErrorKind::Tag,
        ))),
    }
}

/// `{ ... }` 内のプロパティをパースする。カンマ区切り・改行区切り・混在のいずれにも対応。
/// Parse properties inside `{ ... }`, separated by commas and/or whitespace.
///
/// Supports both comma-separated (`channel 10, note c2`) and
/// newline-separated (one property per line) formats, as well as
/// any mix of the two.
fn parse_instrument_props(input: &str) -> IResult<&str, Vec<InstrumentProp>> {
    let (input, first) = parse_instrument_prop(input)?;
    let mut props = vec![first];
    let mut input = input;
    loop {
        let (trimmed, _) = ws(input)?;
        // Skip optional comma
        let trimmed = if let Ok((rest, _)) = char::<&str, nom::error::Error<&str>>(',')(trimmed) {
            ws(rest)?.0
        } else {
            trimmed
        };
        // Try to parse the next property; stop if none found
        if let Ok((rest, prop)) = parse_instrument_prop(trimmed) {
            props.push(prop);
            input = rest;
        } else {
            input = trimmed;
            break;
        }
    }
    Ok((input, props))
}

/// インストゥルメント1行をパースする: `name { channel 10, note c2, ... }`
/// Parse a single instrument line: `name { channel 10, note c2, ... }`
fn parse_instrument(input: &str) -> IResult<&str, KitInstrument> {
    let (input, name) = identifier(input)?;
    let (input, _) = ws(input)?;
    let (input, props) = delimited(
        char('{'),
        preceded(ws, terminated(parse_instrument_props, ws)),
        char('}'),
    )(input)?;

    let mut channel = None;
    let mut note = None;
    let mut gate_normal = None;
    let mut gate_staccato = None;
    let mut velocity_normal = None;
    let mut velocity_accent = None;
    let mut velocity_ghost = None;
    let mut unresolved = UnresolvedKitInstrumentVarRefs::default();

    for prop in props {
        match prop {
            InstrumentProp::Channel(v) => {
                // DSL の channel 値は 1-based。範囲外 (0 や 17 以上) は parse error として弾く。
                // DSL channel value is 1-based; reject out-of-range (e.g. 0 or 17+) as parse error.
                let ch = MidiChannel::from_one_based(v).map_err(|_| {
                    nom::Err::Failure(nom::error::Error::new(input, nom::error::ErrorKind::Verify))
                })?;
                channel = Some(ch);
            }
            InstrumentProp::ChannelRef(r) => {
                unresolved.channel = Some(r);
                // 変数解決前の placeholder (resolver が後段で設定)
                // Placeholder before variable resolution (set by resolver later)
                channel = Some(MidiChannel::from_zero_based(0).unwrap());
            }
            InstrumentProp::Note(v) => note = Some(v),
            InstrumentProp::GateNormal(v) => gate_normal = Some(v),
            InstrumentProp::GateNormalRef(r) => {
                unresolved.gate_normal = Some(r);
                gate_normal = Some(0); // placeholder
            }
            InstrumentProp::GateStaccato(v) => gate_staccato = Some(v),
            InstrumentProp::GateStaccatoRef(r) => {
                unresolved.gate_staccato = Some(r);
                gate_staccato = Some(0); // placeholder
            }
            InstrumentProp::VelocityNormal(v) => velocity_normal = Some(v),
            InstrumentProp::VelocityNormalRef(r) => {
                unresolved.velocity_normal = Some(r);
                velocity_normal = Some(0); // placeholder
            }
            InstrumentProp::VelocityAccent(v) => velocity_accent = Some(v),
            InstrumentProp::VelocityAccentRef(r) => {
                unresolved.velocity_accent = Some(r);
                velocity_accent = Some(0); // placeholder
            }
            InstrumentProp::VelocityGhost(v) => velocity_ghost = Some(v),
            InstrumentProp::VelocityGhostRef(r) => {
                unresolved.velocity_ghost = Some(r);
                velocity_ghost = Some(0); // placeholder
            }
        }
    }

    let channel = channel.ok_or_else(|| {
        nom::Err::Failure(nom::error::Error::new(input, nom::error::ErrorKind::Tag))
    })?;
    let note = note.ok_or_else(|| {
        nom::Err::Failure(nom::error::Error::new(input, nom::error::ErrorKind::Tag))
    })?;

    Ok((
        input,
        KitInstrument {
            name: name.to_string(),
            channel,
            note,
            gate_normal,
            gate_staccato,
            velocity_normal,
            velocity_accent,
            velocity_ghost,
            unresolved,
        },
    ))
}

/// キットブロック全体をパースする。
/// Parse a full kit block.
pub fn parse_kit(input: &str) -> IResult<&str, KitDef> {
    let (input, _) = tag(TopLevelKeyword::Kit.keyword())(input)?;
    let (input, _) = ws1(input)?;
    let (input, name) = identifier(input)?;
    let (input, _) = ws(input)?;
    let (input, _) = char('{')(input)?;
    let (input, _) = ws(input)?;

    // Parse device line
    let (input, _) = tag(KitKeyword::Device.keyword())(input)?;
    let (input, _) = ws1(input)?;
    let (input, device) = identifier(input)?;
    let (input, _) = ws(input)?;

    // Parse instruments
    let (input, instruments) = many1(terminated(parse_instrument, ws))(input)?;

    let (input, _) = char('}')(input)?;

    Ok((
        input,
        KitDef {
            name: name.to_string(),
            device: device.to_string(),
            instruments,
        },
    ))
}

/// この構文の説明と例文（文法チュートリアルの素材。`lsp::tutorial` が集める）
/// Syntax docs for this parser (tutorial material collected by `lsp::tutorial`).
pub const DOCS: &[SyntaxDoc] = &[
    SyntaxDoc {
        id: "kit",
        title_ja: "キット (kit)",
        title_en: "Kit (kit)",
        desc_ja: &[
            "ドラム系の楽器をまとめて定義する。device はキット単位で指定する。",
            "記法: 楽器名 { channel チャンネル, note 音名オクターブ }",
            "シャープは fs2 のような s 形式を推奨（f#2 も可）。",
            "区切りはカンマでも改行でもよい。",
        ],
        desc_en: &[
            "Defines drum instruments together. The device is set per kit.",
            "Syntax: name { channel CH, note NOTE+OCTAVE }",
            "Write sharps in the s form like fs2 (f#2 is also accepted).",
            "Properties are separated by commas or newlines.",
        ],
        example: "kit tr808 {\n\tdevice my_synth\n\tkick { channel 10, note c2 }\n\tsnare { channel 10, note d2 }\n\thihat { channel 10, note fs2 }\n}",
        render: ExampleRender::Live,
        list: None,
    },
    SyntaxDoc {
        id: "kit.options",
        title_ja: "キットの gate / velocity",
        title_en: "Kit gate / velocity",
        desc_ja: &[
            "gate_normal / gate_staccato で通常・スタッカート時のゲート長を指定する。",
            "velocity_normal / velocity_accent / velocity_ghost は",
            "x / X / o ヒットの既定ベロシティを上書きする（省略時は既定値）。",
        ],
        desc_en: &[
            "gate_normal / gate_staccato set the gate for normal / staccato notes.",
            "velocity_normal / velocity_accent / velocity_ghost override",
            "the default velocity of x / X / o hits (defaults if omitted).",
        ],
        example: "kit tr808_tight {\n\tdevice my_synth\n\tkick { channel 10, note c2, gate_normal 50, gate_staccato 20 }\n\tsnare { channel 10, note d2, velocity_accent 120, velocity_ghost 30 }\n\thihat { channel 10, note fs2, gate_normal 30 }\n}",
        render: ExampleRender::Live,
        list: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// 構文ドキュメントの例文がパーサで最後まで解析できる
    /// Every syntax-doc example parses fully.
    #[test]
    fn docs_examples_parse() {
        assert!(!DOCS.is_empty());
        crate::parser::assert_docs_parse(DOCS);
    }

    #[test]
    fn test_full_kit_with_multiple_instruments() {
        let input = r#"kit tr808 {
  device mutant_brain
  bd    { channel 10, note c2, gate_normal 50, gate_staccato 20 }
  snare { channel 10, note d2 }
  hh    { channel 10, note f#2, gate_normal 30, gate_staccato 10 }
  oh    { channel 10, note a#2, gate_normal 80 }
  clap  { channel 10, note d#2 }
}"#;
        let (rest, kit) = parse_kit(input).unwrap();
        assert_eq!(rest, "");
        assert_eq!(kit.name, "tr808");
        assert_eq!(kit.device, "mutant_brain");
        assert_eq!(kit.instruments.len(), 5);

        // bd
        let bd = &kit.instruments[0];
        assert_eq!(bd.name, "bd");
        assert_eq!(bd.channel.as_one_based(), 10);
        assert_eq!(
            bd.note,
            KitInstrumentNote {
                name: NoteName::C,
                octave: 2
            }
        );
        assert_eq!(bd.gate_normal, Some(50));
        assert_eq!(bd.gate_staccato, Some(20));

        // snare - minimal (channel + note only)
        let snare = &kit.instruments[1];
        assert_eq!(snare.name, "snare");
        assert_eq!(snare.channel.as_one_based(), 10);
        assert_eq!(
            snare.note,
            KitInstrumentNote {
                name: NoteName::D,
                octave: 2
            }
        );
        assert_eq!(snare.gate_normal, None);
        assert_eq!(snare.gate_staccato, None);

        // hh - sharp note
        let hh = &kit.instruments[2];
        assert_eq!(
            hh.note,
            KitInstrumentNote {
                name: NoteName::Fs,
                octave: 2
            }
        );
        assert_eq!(hh.gate_normal, Some(30));
        assert_eq!(hh.gate_staccato, Some(10));

        // oh - a#2
        let oh = &kit.instruments[3];
        assert_eq!(
            oh.note,
            KitInstrumentNote {
                name: NoteName::As,
                octave: 2
            }
        );
        assert_eq!(oh.gate_normal, Some(80));
        assert_eq!(oh.gate_staccato, None);

        // clap - d#2
        let clap = &kit.instruments[4];
        assert_eq!(
            clap.note,
            KitInstrumentNote {
                name: NoteName::Ds,
                octave: 2
            }
        );
    }

    #[test]
    fn test_minimal_instrument() {
        let input = r#"kit minimal {
  device test_dev
  kick { channel 1, note c4 }
}"#;
        let (_, kit) = parse_kit(input).unwrap();
        assert_eq!(kit.instruments.len(), 1);
        let kick = &kit.instruments[0];
        assert_eq!(kick.name, "kick");
        assert_eq!(kick.channel.as_one_based(), 1);
        assert_eq!(
            kick.note,
            KitInstrumentNote {
                name: NoteName::C,
                octave: 4
            }
        );
        assert_eq!(kick.gate_normal, None);
        assert_eq!(kick.gate_staccato, None);
    }

    #[test]
    fn test_sharp_and_flat_notes() {
        let input = r#"kit notes_test {
  device dev
  a { channel 1, note f#2 }
  b { channel 1, note a#2 }
  c { channel 1, note d#2 }
}"#;
        let (_, kit) = parse_kit(input).unwrap();
        assert_eq!(kit.instruments[0].note.name, NoteName::Fs);
        assert_eq!(kit.instruments[1].note.name, NoteName::As);
        assert_eq!(kit.instruments[2].note.name, NoteName::Ds);
    }

    /// 改行区切り（カンマなし）のkit定義がパースできることを検証する。
    /// Verify that kit definitions with newline-separated properties (no commas) can be parsed.
    /// tree-sitter文法と一貫した構文をサポートする。
    /// Supports syntax consistent with tree-sitter grammar.
    #[test]
    fn test_kit_with_newline_separated_props() {
        let input = r#"kit tr808 {
  device my_synth
  kick {
    channel 10
    note c2
  }
  snare {
    channel 10
    note d2
  }
  hihat {
    channel 10
    note f#2
  }
}"#;
        let (rest, kit) = parse_kit(input).unwrap();
        assert_eq!(rest, "");
        assert_eq!(kit.name, "tr808");
        assert_eq!(kit.device, "my_synth");
        assert_eq!(kit.instruments.len(), 3);

        let kick = &kit.instruments[0];
        assert_eq!(kick.name, "kick");
        assert_eq!(kick.channel.as_one_based(), 10);
        assert_eq!(
            kick.note,
            KitInstrumentNote {
                name: NoteName::C,
                octave: 2
            }
        );

        let snare = &kit.instruments[1];
        assert_eq!(snare.name, "snare");
        assert_eq!(snare.channel.as_one_based(), 10);
        assert_eq!(
            snare.note,
            KitInstrumentNote {
                name: NoteName::D,
                octave: 2
            }
        );

        let hihat = &kit.instruments[2];
        assert_eq!(hihat.name, "hihat");
        assert_eq!(hihat.channel.as_one_based(), 10);
        assert_eq!(
            hihat.note,
            KitInstrumentNote {
                name: NoteName::Fs,
                octave: 2
            }
        );
    }

    /// カンマと改行が混在するkit定義がパースできることを検証する。
    /// Verify that kit definitions with mixed comma and newline separators can be parsed.
    #[test]
    fn test_kit_with_mixed_separators() {
        let input = r#"kit mixed {
  device dev
  kick { channel 10, note c2 }
  snare {
    channel 10
    note d2
  }
}"#;
        let (rest, kit) = parse_kit(input).unwrap();
        assert_eq!(rest, "");
        assert_eq!(kit.instruments.len(), 2);
        assert_eq!(kit.instruments[0].name, "kick");
        assert_eq!(kit.instruments[1].name, "snare");
    }

    #[test]
    fn test_parse_instrument_note() {
        let (_, note) = parse_instrument_note("c2").unwrap();
        assert_eq!(
            note,
            KitInstrumentNote {
                name: NoteName::C,
                octave: 2
            }
        );

        let (_, note) = parse_instrument_note("f#2").unwrap();
        assert_eq!(
            note,
            KitInstrumentNote {
                name: NoteName::Fs,
                octave: 2
            }
        );

        let (_, note) = parse_instrument_note("a#2").unwrap();
        assert_eq!(
            note,
            KitInstrumentNote {
                name: NoteName::As,
                octave: 2
            }
        );
    }

    /// channel に変数参照を使ったkit定義がパースできることを検証する（§6 変数展開）。
    /// Verify that a kit definition with a variable reference for channel can be parsed (§6 variable expansion).
    #[test]
    fn test_kit_instrument_with_channel_var_ref() {
        let input = "kit drums {\n  device td3\n  bd { channel drum_ch, note c2 }\n}";
        let (_, kit) = parse_kit(input).unwrap();
        // 変数解決前の placeholder (resolver が後段で設定)
        // Placeholder before variable resolution (set by resolver later)
        assert_eq!(kit.instruments[0].channel.as_zero_based(), 0);
        assert_eq!(
            kit.instruments[0].unresolved.channel,
            Some("drum_ch".to_string())
        );
    }

    /// gate_normal と gate_staccato に変数参照を使ったkit定義がパースできることを検証する（§6 変数展開）。
    /// Verify that a kit definition with variable references for gate_normal and gate_staccato can be parsed (§6 variable expansion).
    #[test]
    fn test_kit_instrument_with_gate_var_refs() {
        let input = "kit drums {\n  device td3\n  bd { channel 10, note c2, gate_normal gn_val, gate_staccato gs_val }\n}";
        let (_, kit) = parse_kit(input).unwrap();
        assert_eq!(
            kit.instruments[0].unresolved.gate_normal,
            Some("gn_val".to_string())
        );
        assert_eq!(
            kit.instruments[0].unresolved.gate_staccato,
            Some("gs_val".to_string())
        );
    }

    /// kit インストゥルメントに velocity_normal/accent/ghost のリテラルを指定できること。
    /// Verify literal velocity_normal/accent/ghost can be set on a kit instrument.
    #[test]
    fn test_kit_instrument_with_velocity_literals() {
        let input = "kit drums {\n  device td3\n  sn { channel 10, note d2, velocity_normal 90, velocity_accent 120, velocity_ghost 30 }\n}";
        let (_, kit) = parse_kit(input).unwrap();
        let sn = &kit.instruments[0];
        assert_eq!(sn.velocity_normal, Some(90));
        assert_eq!(sn.velocity_accent, Some(120));
        assert_eq!(sn.velocity_ghost, Some(30));
    }

    /// kit インストゥルメントの velocity_normal/accent/ghost に変数参照を使えること（§6）。
    /// Verify velocity_normal/accent/ghost variable references on a kit instrument (§6).
    #[test]
    fn test_kit_instrument_with_velocity_var_refs() {
        let input = "kit drums {\n  device td3\n  sn { channel 10, note d2, velocity_normal vn, velocity_accent va, velocity_ghost vg }\n}";
        let (_, kit) = parse_kit(input).unwrap();
        let sn = &kit.instruments[0];
        assert_eq!(sn.unresolved.velocity_normal, Some("vn".to_string()));
        assert_eq!(sn.unresolved.velocity_accent, Some("va".to_string()));
        assert_eq!(sn.unresolved.velocity_ghost, Some("vg".to_string()));
    }

    /// kit 内の `channel 0` は無効。parse error として弾かれること。
    /// `channel 0` inside a kit is invalid. Verify it is rejected as a parse error.
    #[test]
    fn test_kit_channel_zero_is_rejected() {
        let input = "kit drums {\n  device td3\n  bd { channel 0, note c2 }\n}";
        let result = parse_kit(input);
        assert!(
            result.is_err(),
            "kit 内の channel 0 は parse error になるはず"
        );
    }

    /// kit 内の `channel 17` は無効。parse error として弾かれること。
    /// `channel 17` inside a kit is invalid. Verify it is rejected as a parse error.
    #[test]
    fn test_kit_channel_seventeen_is_rejected() {
        let input = "kit drums {\n  device td3\n  bd { channel 17, note c2 }\n}";
        let result = parse_kit(input);
        assert!(
            result.is_err(),
            "kit 内の channel 17 は parse error になるはず"
        );
    }
}
