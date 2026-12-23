use nom::{bytes::complete::tag, combinator::map, IResult};

use crate::ast::doc::{ExampleRender, SyntaxDoc};
use crate::ast::instrument::{CcMapping, InstrumentDef, InstrumentKeyword, InstrumentNote};
use crate::ast::unresolved::UnresolvedVarRefs;
use crate::ast::var::VarDef;
use crate::ast::TopLevelKeyword;
use crate::domain::channel::MidiChannel;
use crate::parser::common::{
    identifier, keyword, note_name, parse_u8, parse_u8_or_identifier, ws, ws1, Either,
};
use crate::parser::var::parse_var;

/// 数値または変数参照の値をパースし、対応するプロパティにする（§6 変数展開）
/// Parse a numeric value or a variable reference into the matching property (§6 variable expansion)
///
/// # Arguments
/// * `input` - 値の先頭から始まる入力 / Input starting at the value
/// * `literal` - 数値から作るプロパティ / Property built from a number
/// * `var_ref` - 変数名から作るプロパティ / Property built from a variable name
fn parse_u8_property(
    input: &str,
    literal: fn(u8) -> InstrumentProperty,
    var_ref: fn(String) -> InstrumentProperty,
) -> IResult<&str, InstrumentProperty> {
    map(parse_u8_or_identifier, |value| match value {
        Either::Left(v) => literal(v),
        Either::Right(r) => var_ref(r.to_string()),
    })(input)
}

/// ノートの値（音名＋オクターブ）をパースする: `<note_name><octave>`
/// Parse the value of `note`: `<note_name><octave>`
fn parse_note_value(input: &str) -> IResult<&str, InstrumentNote> {
    let (input, name) = note_name(input)?;
    let (input, octave) = parse_u8(input)?;
    Ok((input, InstrumentNote { name, octave }))
}

/// CCマッピングの値をパースする: `<alias> <cc_number|var_ref>`（§6 変数展開）
/// Parse the value of `cc`: `<alias> <cc_number|var_ref>` (§6 variable expansion)
fn parse_cc_value(input: &str) -> IResult<&str, InstrumentProperty> {
    let (input, alias) = identifier(input)?;
    let (input, _) = ws1(input)?;
    let (input, val) = parse_u8_or_identifier(input)?;
    match val {
        Either::Left(cc_number) => Ok((
            input,
            InstrumentProperty::Cc(CcMapping {
                alias: alias.to_string(),
                cc_number,
                cc_number_ref: None,
            }),
        )),
        Either::Right(var_ref) => Ok((
            input,
            InstrumentProperty::CcRef {
                alias: alias.to_string(),
                cc_number_ref: var_ref.to_string(),
            },
        )),
    }
}

/// インストゥルメントブロック内でパースされるプロパティ
/// Property parsed from inside an instrument block.
enum InstrumentProperty {
    /// デバイス名 / Device name
    Device(String),
    /// MIDIチャンネル / MIDI channel
    Channel(u8),
    /// channel の変数参照（§6 変数展開）/ Variable reference for channel (§6)
    ChannelRef(String),
    /// ノート（ドラム等の固定音） / Note (fixed pitch for drums, etc.)
    Note(InstrumentNote),
    /// 通常ゲート値 / Normal gate value
    GateNormal(u8),
    /// gate_normal の変数参照（§6 変数展開）/ Variable reference for gate_normal (§6)
    GateNormalRef(String),
    /// スタッカートゲート値 / Staccato gate value
    GateStaccato(u8),
    /// gate_staccato の変数参照（§6 変数展開）/ Variable reference for gate_staccato (§6)
    GateStaccatoRef(String),
    /// 通常ベロシティ / Normal velocity
    VelocityNormal(u8),
    /// velocity_normal の変数参照（§6 変数展開）/ Variable reference for velocity_normal (§6)
    VelocityNormalRef(String),
    /// アクセントベロシティ / Accent velocity
    VelocityAccent(u8),
    /// velocity_accent の変数参照（§6 変数展開）/ Variable reference for velocity_accent (§6)
    VelocityAccentRef(String),
    /// ゴーストベロシティ / Ghost velocity
    VelocityGhost(u8),
    /// velocity_ghost の変数参照（§6 変数展開）/ Variable reference for velocity_ghost (§6)
    VelocityGhostRef(String),
    /// CCマッピング / CC mapping
    Cc(CcMapping),
    /// cc の変数参照（cc_number のみ）（§6 変数展開）/ CC with variable reference for cc_number (§6)
    CcRef {
        alias: String,
        cc_number_ref: String,
    },
    /// ブロック内ローカル変数定義（§6.1）/ Local variable definition (§6.1)
    Var(VarDef),
}

/// `var` 以外のプロパティ行を1つパースする: `<keyword> <value>`
/// Parse a single property line other than `var`: `<keyword> <value>`
///
/// # Errors
/// 未知の語、`var`、または値が不正な場合。位置は呼び出し側で揃える
/// If the word is unknown or `var`, or the value is invalid. The caller
/// normalizes the position
fn parse_keyword_property(input: &str) -> IResult<&str, InstrumentProperty> {
    let (value, key) = keyword::<InstrumentKeyword>(input)?;
    let (value, _) = ws1(value)?;
    match key {
        InstrumentKeyword::Device => map(identifier, |dev| {
            InstrumentProperty::Device(dev.to_string())
        })(value),
        InstrumentKeyword::Channel => parse_u8_property(
            value,
            InstrumentProperty::Channel,
            InstrumentProperty::ChannelRef,
        ),
        InstrumentKeyword::Note => map(parse_note_value, InstrumentProperty::Note)(value),
        InstrumentKeyword::GateNormal => parse_u8_property(
            value,
            InstrumentProperty::GateNormal,
            InstrumentProperty::GateNormalRef,
        ),
        InstrumentKeyword::GateStaccato => parse_u8_property(
            value,
            InstrumentProperty::GateStaccato,
            InstrumentProperty::GateStaccatoRef,
        ),
        InstrumentKeyword::VelocityNormal => parse_u8_property(
            value,
            InstrumentProperty::VelocityNormal,
            InstrumentProperty::VelocityNormalRef,
        ),
        InstrumentKeyword::VelocityAccent => parse_u8_property(
            value,
            InstrumentProperty::VelocityAccent,
            InstrumentProperty::VelocityAccentRef,
        ),
        InstrumentKeyword::VelocityGhost => parse_u8_property(
            value,
            InstrumentProperty::VelocityGhost,
            InstrumentProperty::VelocityGhostRef,
        ),
        InstrumentKeyword::Cc => parse_cc_value(value),
        // 正しい `var` 行は parse_property が先に読むので、ここに来るのは不正な行だけ
        // parse_property reads valid `var` lines first, so only invalid ones reach here
        InstrumentKeyword::Var => Err(property_error(input)),
    }
}

/// プロパティ行の先頭を指すエラーを作る
/// Build an error pointing at the start of a property line
fn property_error(input: &str) -> nom::Err<nom::error::Error<&str>> {
    nom::Err::Error(nom::error::Error::new(input, nom::error::ErrorKind::Alt))
}

/// インストゥルメントプロパティ行を1つパースする
///
/// `var` は直後の空白が無くても読める（`varx = 1` は `var x = 1` と同じ）ので、
/// 語単位で照合する他のプロパティより先に試す。
///
/// Parse a single instrument property line.
///
/// `var` needs no following whitespace (`varx = 1` equals `var x = 1`), so it is
/// tried before the other properties, which are matched as whole words.
///
/// # Errors
/// どの失敗も行の先頭を指す `nom::Err::Error` にする
/// Every failure becomes a `nom::Err::Error` at the start of the line
fn parse_property(input: &str) -> IResult<&str, InstrumentProperty> {
    if let Ok((rest, v)) = parse_var(input) {
        return Ok((rest, InstrumentProperty::Var(v)));
    }
    parse_keyword_property(input).map_err(|_| property_error(input))
}

/// インストゥルメントブロック全体をパースする: `instrument <name> { ... }`
/// Parse a full `instrument <name> { ... }` block.
pub fn parse_instrument(input: &str) -> IResult<&str, InstrumentDef> {
    let (input, _) = ws(input)?;
    let (input, _) = tag(TopLevelKeyword::Instrument.keyword())(input)?;
    let (input, _) = ws1(input)?;
    let (input, name) = identifier(input)?;
    let (input, _) = ws(input)?;
    let (input, _) = tag("{")(input)?;

    let mut device = None;
    let mut channel = None;
    let mut note = None;
    let mut gate_normal = None;
    let mut gate_staccato = None;
    let mut velocity_normal = None;
    let mut velocity_accent = None;
    let mut velocity_ghost = None;
    let mut cc_mappings = Vec::new();
    let mut local_vars = Vec::new();
    let mut unresolved = UnresolvedVarRefs::default();

    let mut rest = input;
    loop {
        let (input, _) = ws(rest)?;
        if let Ok((input, _)) = tag::<&str, &str, nom::error::Error<&str>>("}")(input) {
            rest = input;
            break;
        }
        let (input, prop) = parse_property(input)?;
        match prop {
            InstrumentProperty::Device(d) => device = Some(d),
            InstrumentProperty::Channel(c) => {
                // DSL の channel 値は 1-based。範囲外 (0 や 17 以上) は parse error として弾く。
                // DSL channel value is 1-based; reject out-of-range (e.g. 0 or 17+) as parse error.
                let ch = MidiChannel::from_one_based(c).map_err(|_| {
                    nom::Err::Failure(nom::error::Error::new(rest, nom::error::ErrorKind::Verify))
                })?;
                channel = Some(ch);
            }
            InstrumentProperty::ChannelRef(r) => {
                unresolved.channel = Some(r);
                // 変数解決前のプレースホルダ (resolver が後段で正しい値で上書きする)
                // Placeholder before variable resolution (overwritten by resolver later)
                channel = Some(MidiChannel::from_zero_based(0).unwrap());
            }
            InstrumentProperty::Note(n) => note = Some(n),
            InstrumentProperty::GateNormal(g) => gate_normal = Some(g),
            InstrumentProperty::GateNormalRef(r) => {
                unresolved.gate_normal = Some(r);
                gate_normal = Some(0); // placeholder
            }
            InstrumentProperty::GateStaccato(g) => gate_staccato = Some(g),
            InstrumentProperty::GateStaccatoRef(r) => {
                unresolved.gate_staccato = Some(r);
                gate_staccato = Some(0); // placeholder
            }
            InstrumentProperty::VelocityNormal(v) => velocity_normal = Some(v),
            InstrumentProperty::VelocityNormalRef(r) => {
                unresolved.velocity_normal = Some(r);
                velocity_normal = Some(0); // placeholder
            }
            InstrumentProperty::VelocityAccent(v) => velocity_accent = Some(v),
            InstrumentProperty::VelocityAccentRef(r) => {
                unresolved.velocity_accent = Some(r);
                velocity_accent = Some(0); // placeholder
            }
            InstrumentProperty::VelocityGhost(v) => velocity_ghost = Some(v),
            InstrumentProperty::VelocityGhostRef(r) => {
                unresolved.velocity_ghost = Some(r);
                velocity_ghost = Some(0); // placeholder
            }
            InstrumentProperty::Cc(cc) => cc_mappings.push(cc),
            InstrumentProperty::CcRef {
                alias,
                cc_number_ref,
            } => {
                cc_mappings.push(CcMapping {
                    alias,
                    cc_number: 0, // placeholder
                    cc_number_ref: Some(cc_number_ref),
                });
            }
            InstrumentProperty::Var(v) => local_vars.push(v),
        }
        rest = input;
    }

    let device = device.ok_or_else(|| {
        nom::Err::Failure(nom::error::Error::new(rest, nom::error::ErrorKind::Tag))
    })?;
    let channel = channel.ok_or_else(|| {
        nom::Err::Failure(nom::error::Error::new(rest, nom::error::ErrorKind::Tag))
    })?;

    Ok((
        rest,
        InstrumentDef {
            name: name.to_string(),
            device,
            channel,
            note,
            gate_normal,
            gate_staccato,
            velocity_normal,
            velocity_accent,
            velocity_ghost,
            cc_mappings,
            local_vars,
            unresolved,
        },
    ))
}

/// この構文の説明と例文（文法チュートリアルの素材。`lsp::tutorial` が集める）
/// Syntax docs for this parser (tutorial material collected by `lsp::tutorial`).
pub const DOCS: &[SyntaxDoc] = &[
    SyntaxDoc {
        id: "instrument",
        title_ja: "楽器定義 (instrument)",
        title_en: "Instrument definition (instrument)",
        desc_ja: &[
            "device と MIDI チャンネル（1〜16）の組に名前を付ける。",
            "記法: instrument 名前 { device デバイス名  channel 番号 }",
            "cc 別名 CC番号 で CC に別名を付け、clip_cc で 楽器.別名 として使う。",
        ],
        desc_en: &[
            "Names a pair of a device and a MIDI channel (1-16).",
            "Syntax: instrument NAME { device DEVICE  channel N }",
            "cc ALIAS NUMBER names a CC; clip_cc uses it as INSTRUMENT.ALIAS.",
        ],
        example: "instrument bass {\n\tdevice my_synth\n\tchannel 1\n\tcc cutoff 74\n}\n\ninstrument lead {\n\tdevice my_synth\n\tchannel 2\n}",
        render: ExampleRender::Live,
        list: None,
    },
    SyntaxDoc {
        id: "instrument.gate_velocity",
        title_ja: "Gate 比率と velocity の既定値",
        title_en: "Default gate ratio and velocity",
        desc_ja: &[
            "gate_normal / gate_staccato: Gate 比率 %（既定 80 / 40、100 でレガート）",
            "velocity_normal / _accent / _ghost: 既定 velocity（既定 100 / 127 / 40）",
            "accent / ghost はドラムの X / o で使う。値には変数も書ける。",
        ],
        desc_en: &[
            "gate_normal / gate_staccato: gate ratio % (default 80 / 40; 100 = legato)",
            "velocity_normal / _accent / _ghost: default velocity (100 / 127 / 40)",
            "accent / ghost apply to drum hits X / o. Values may be variables.",
        ],
        example: "instrument pad {\n\tdevice my_synth\n\tchannel 3\n\tgate_normal 100\n\tgate_staccato 60\n\tvelocity_normal 90\n}",
        render: ExampleRender::Live,
        list: None,
    },
    SyntaxDoc {
        id: "instrument.note",
        title_ja: "固定ノート (note)",
        title_en: "Fixed note (note)",
        desc_ja: &[
            "note 音名オクターブ で、常にその音を鳴らす楽器（ドラム等）にする。",
            "複数のドラムをまとめるなら kit を使うと便利。",
        ],
        desc_en: &[
            "note NOTE_OCTAVE makes an instrument that always plays that pitch (drums).",
            "To group several drums, a kit is more convenient.",
        ],
        example: "instrument cowbell {\n\tdevice my_synth\n\tchannel 10\n\tnote gs3\n\tgate_normal 50\n}",
        render: ExampleRender::Live,
        list: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::pitch::NoteName;

    /// 構文ドキュメントの例文がパーサで最後まで解析できる
    /// Every syntax-doc example parses fully.
    #[test]
    fn docs_examples_parse() {
        assert!(!DOCS.is_empty());
        crate::parser::assert_docs_parse(DOCS);
    }

    #[test]
    fn test_full_instrument() {
        let input = r#"instrument bass {
  device mutant_brain
  channel 1
  gate_normal 80
  gate_staccato 40
  cc cutoff 74
  cc resonance 71
}"#;
        let (rest, inst) = parse_instrument(input).unwrap();
        assert_eq!(rest.trim(), "");
        assert_eq!(inst.name, "bass");
        assert_eq!(inst.device, "mutant_brain");
        assert_eq!(inst.channel.as_one_based(), 1);
        assert_eq!(inst.note, None);
        assert_eq!(inst.gate_normal, Some(80));
        assert_eq!(inst.gate_staccato, Some(40));
        assert_eq!(inst.cc_mappings.len(), 2);
        assert_eq!(inst.cc_mappings[0].alias, "cutoff");
        assert_eq!(inst.cc_mappings[0].cc_number, 74);
        assert_eq!(inst.cc_mappings[1].alias, "resonance");
        assert_eq!(inst.cc_mappings[1].cc_number, 71);
    }

    #[test]
    fn test_minimal_instrument() {
        let input = r#"instrument synth {
  device mb
  channel 3
}"#;
        let (rest, inst) = parse_instrument(input).unwrap();
        assert_eq!(rest.trim(), "");
        assert_eq!(inst.name, "synth");
        assert_eq!(inst.device, "mb");
        assert_eq!(inst.channel.as_one_based(), 3);
        assert_eq!(inst.note, None);
        assert_eq!(inst.gate_normal, None);
        assert_eq!(inst.gate_staccato, None);
        assert!(inst.cc_mappings.is_empty());
    }

    #[test]
    fn test_drum_instrument_with_note() {
        let input = r#"instrument bd {
  device mutant_brain
  channel 10
  note c2
  gate_normal 50
  gate_staccato 20
}"#;
        let (rest, inst) = parse_instrument(input).unwrap();
        assert_eq!(rest.trim(), "");
        assert_eq!(inst.name, "bd");
        assert_eq!(inst.channel.as_one_based(), 10);
        let note = inst.note.unwrap();
        assert_eq!(note.name, NoteName::C);
        assert_eq!(note.octave, 2);
    }

    #[test]
    fn test_arbitrary_property_order() {
        let input = r#"instrument lead {
  gate_staccato 30
  cc vibrato 1
  channel 2
  gate_normal 90
  device mb
}"#;
        let (rest, inst) = parse_instrument(input).unwrap();
        assert_eq!(rest.trim(), "");
        assert_eq!(inst.name, "lead");
        assert_eq!(inst.device, "mb");
        assert_eq!(inst.channel.as_one_based(), 2);
        assert_eq!(inst.gate_normal, Some(90));
        assert_eq!(inst.gate_staccato, Some(30));
        assert_eq!(inst.cc_mappings.len(), 1);
        assert_eq!(inst.cc_mappings[0].alias, "vibrato");
        assert_eq!(inst.cc_mappings[0].cc_number, 1);
    }

    /// ブロック内 var 定義をパースできること（§6.1）
    /// Verify that var definitions inside instrument blocks are parsed (§6.1)
    #[test]
    fn test_instrument_with_local_vars() {
        let input = r#"instrument bass {
  var ch = 3
  device mutant_brain
  channel 3
}"#;
        let (rest, inst) = parse_instrument(input).unwrap();
        assert_eq!(rest.trim(), "");
        assert_eq!(inst.name, "bass");
        assert_eq!(inst.device, "mutant_brain");
        assert_eq!(inst.channel.as_one_based(), 3);
        assert_eq!(inst.local_vars.len(), 1);
        assert_eq!(inst.local_vars[0].name, "ch");
        assert_eq!(inst.local_vars[0].value, "3");
    }

    /// 複数の var がブロック内でパースできること
    /// Verify that multiple vars can be parsed inside a block
    #[test]
    fn test_instrument_with_multiple_local_vars() {
        let input = r#"instrument lead {
  var dev = mb
  var ch = 2
  device mb
  channel 2
}"#;
        let (rest, inst) = parse_instrument(input).unwrap();
        assert_eq!(rest.trim(), "");
        assert_eq!(inst.local_vars.len(), 2);
        assert_eq!(inst.local_vars[0].name, "dev");
        assert_eq!(inst.local_vars[0].value, "mb");
        assert_eq!(inst.local_vars[1].name, "ch");
        assert_eq!(inst.local_vars[1].value, "2");
    }

    /// var なしのインストゥルメントで local_vars が空であること
    /// Verify local_vars is empty when no vars are defined
    #[test]
    fn test_instrument_no_local_vars() {
        let input = r#"instrument synth {
  device mb
  channel 1
}"#;
        let (_, inst) = parse_instrument(input).unwrap();
        assert!(inst.local_vars.is_empty());
    }

    #[test]
    fn test_instrument_with_channel_var_ref() {
        let input = "instrument bass {\n  device mutant_brain\n  channel bass_ch\n}";
        let (_, inst) = parse_instrument(input).unwrap();
        assert_eq!(inst.name, "bass");
        assert_eq!(inst.device, "mutant_brain");
        // 変数解決前の placeholder (resolver が後段で設定)
        // Placeholder before variable resolution (set by resolver later)
        assert_eq!(inst.channel.as_zero_based(), 0);
        assert_eq!(inst.unresolved.channel, Some("bass_ch".to_string()));
    }

    #[test]
    fn test_instrument_with_device_var_ref() {
        let input = "instrument bass {\n  device dev\n  channel 1\n}";
        let (_, inst) = parse_instrument(input).unwrap();
        assert_eq!(inst.name, "bass");
        assert_eq!(inst.channel.as_one_based(), 1);
        // device "dev" は予約語でないidentifierなので通常通りパースされる
        // （device は文字列なので変数参照の区別はパーサー段階では不要）
        assert_eq!(inst.device, "dev");
    }

    #[test]
    fn test_instrument_with_gate_var_refs() {
        let input = "instrument bass {\n  device mb\n  channel 1\n  gate_normal gn_val\n  gate_staccato gs_val\n}";
        let (_, inst) = parse_instrument(input).unwrap();
        assert_eq!(inst.unresolved.gate_normal, Some("gn_val".to_string()));
        assert_eq!(inst.unresolved.gate_staccato, Some("gs_val".to_string()));
    }

    /// velocity_normal/accent/ghost のリテラル値がパースできること。
    /// Verify literal velocity_normal/accent/ghost values are parsed.
    #[test]
    fn test_instrument_with_velocity_literals() {
        let input = "instrument piano {\n  device mb\n  channel 1\n  velocity_normal 90\n  velocity_accent 120\n  velocity_ghost 30\n}";
        let (_, inst) = parse_instrument(input).unwrap();
        assert_eq!(inst.velocity_normal, Some(90));
        assert_eq!(inst.velocity_accent, Some(120));
        assert_eq!(inst.velocity_ghost, Some(30));
    }

    /// velocity_normal/accent/ghost の変数参照がパースできること（§6）。
    /// Verify velocity_normal/accent/ghost variable references are parsed (§6).
    #[test]
    fn test_instrument_with_velocity_var_refs() {
        let input = "instrument piano {\n  device mb\n  channel 1\n  velocity_normal vn_val\n  velocity_accent va_val\n  velocity_ghost vg_val\n}";
        let (_, inst) = parse_instrument(input).unwrap();
        assert_eq!(inst.unresolved.velocity_normal, Some("vn_val".to_string()));
        assert_eq!(inst.unresolved.velocity_accent, Some("va_val".to_string()));
        assert_eq!(inst.unresolved.velocity_ghost, Some("vg_val".to_string()));
    }

    /// velocity 系を指定しない場合は None のままであること。
    /// Verify velocity fields stay None when unspecified.
    #[test]
    fn test_instrument_without_velocity() {
        let input = "instrument synth {\n  device mb\n  channel 1\n}";
        let (_, inst) = parse_instrument(input).unwrap();
        assert_eq!(inst.velocity_normal, None);
        assert_eq!(inst.velocity_accent, None);
        assert_eq!(inst.velocity_ghost, None);
    }

    #[test]
    fn test_instrument_with_cc_var_ref() {
        let input = "instrument bass {\n  device mb\n  channel 1\n  cc filter cc_num\n}";
        let (_, inst) = parse_instrument(input).unwrap();
        assert_eq!(inst.cc_mappings.len(), 1);
        assert_eq!(inst.cc_mappings[0].alias, "filter");
        assert_eq!(inst.cc_mappings[0].cc_number, 0); // placeholder
        assert_eq!(
            inst.cc_mappings[0].cc_number_ref,
            Some("cc_num".to_string())
        );
    }

    /// `channel 0` は MIDI チャンネルとして無効。parse error として弾かれること。
    /// `channel 0` is an invalid MIDI channel. Verify that it is rejected as a parse error.
    #[test]
    fn test_channel_zero_is_rejected() {
        let input = "instrument bad {\n  device mb\n  channel 0\n}";
        let result = parse_instrument(input);
        assert!(result.is_err(), "channel 0 は parse error になるはず");
    }

    /// `channel 17` は MIDI チャンネルとして無効。parse error として弾かれること。
    /// `channel 17` is an invalid MIDI channel. Verify that it is rejected as a parse error.
    #[test]
    fn test_channel_seventeen_is_rejected() {
        let input = "instrument bad {\n  device mb\n  channel 17\n}";
        let result = parse_instrument(input);
        assert!(result.is_err(), "channel 17 は parse error になるはず");
    }

    /// 境界値 `channel 16` は parse 成功し、0-based では 15 になること。
    /// Boundary `channel 16` should parse successfully and equal 15 in 0-based form.
    #[test]
    fn test_channel_sixteen_boundary() {
        let input = "instrument max {\n  device mb\n  channel 16\n}";
        let (_, inst) = parse_instrument(input).unwrap();
        assert_eq!(inst.channel.as_one_based(), 16);
        assert_eq!(inst.channel.as_zero_based(), 15);
    }
}
