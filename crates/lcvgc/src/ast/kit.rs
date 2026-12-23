use crate::ast::instrument::InstrumentKeyword;
use crate::ast::keyword::keyword_enum;
use crate::ast::unresolved::UnresolvedKitInstrumentVarRefs;
use crate::ast::TopLevelKeyword;
use crate::domain::channel::MidiChannel;
use crate::domain::pitch::NoteName;

keyword_enum! {
    /// kit 本体のキーワード
    /// Keywords in a kit body
    pub enum KitKeyword {
        /// 使用する device の参照
        /// Reference to the device to use
        Device => TopLevelKeyword::Device.keyword(),
            reserved: TopLevelKeyword::Device.is_reserved(),
            "MIDIデバイス参照";
    }
}

keyword_enum! {
    /// kit 内の楽器のプロパティのキーワード。綴りは `InstrumentKeyword` と共通
    /// Property keywords of an instrument in a kit, spelled as in `InstrumentKeyword`
    pub enum KitInstrumentKeyword {
        /// MIDI チャンネル
        /// MIDI channel
        Channel => InstrumentKeyword::Channel.keyword(),
            reserved: InstrumentKeyword::Channel.is_reserved(),
            InstrumentKeyword::Channel.description();
        /// 常に鳴らす固定ノート
        /// Fixed note to always play
        Note => InstrumentKeyword::Note.keyword(),
            reserved: InstrumentKeyword::Note.is_reserved(),
            InstrumentKeyword::Note.description();
        /// 通常の Gate 比率
        /// Normal gate ratio
        GateNormal => InstrumentKeyword::GateNormal.keyword(),
            reserved: InstrumentKeyword::GateNormal.is_reserved(),
            InstrumentKeyword::GateNormal.description();
        /// スタッカートの Gate 比率
        /// Staccato gate ratio
        GateStaccato => InstrumentKeyword::GateStaccato.keyword(),
            reserved: InstrumentKeyword::GateStaccato.is_reserved(),
            InstrumentKeyword::GateStaccato.description();
        /// 通常ベロシティ
        /// Normal velocity
        VelocityNormal => InstrumentKeyword::VelocityNormal.keyword(),
            reserved: InstrumentKeyword::VelocityNormal.is_reserved(),
            InstrumentKeyword::VelocityNormal.description();
        /// アクセントベロシティ
        /// Accent velocity
        VelocityAccent => InstrumentKeyword::VelocityAccent.keyword(),
            reserved: InstrumentKeyword::VelocityAccent.is_reserved(),
            InstrumentKeyword::VelocityAccent.description();
        /// ゴーストベロシティ
        /// Ghost velocity
        VelocityGhost => InstrumentKeyword::VelocityGhost.keyword(),
            reserved: InstrumentKeyword::VelocityGhost.is_reserved(),
            InstrumentKeyword::VelocityGhost.description();
    }
}

/// キット内インストゥルメントのノート指定
/// Note specification for an instrument within a kit
#[derive(Debug, Clone, PartialEq)]
pub struct KitInstrumentNote {
    /// 音名
    /// Note name
    pub name: NoteName,
    /// オクターブ
    /// Octave
    pub octave: u8,
}

/// キット内のインストゥルメント定義
/// Instrument definition within a kit
#[derive(Debug, Clone, PartialEq)]
pub struct KitInstrument {
    /// インストゥルメント名
    /// Instrument name
    pub name: String,
    /// MIDIチャンネル
    /// MIDI channel
    pub channel: MidiChannel,
    /// MIDIノート指定
    /// MIDI note specification
    pub note: KitInstrumentNote,
    /// 通常ゲート値（オプション、0-127）
    /// Normal gate value (optional, 0-127)
    pub gate_normal: Option<u8>,
    /// スタッカートゲート値（オプション、0-127）
    /// Staccato gate value (optional, 0-127)
    pub gate_staccato: Option<u8>,
    /// 通常ベロシティ（オプション、0-127）。`x`（Normal）ヒットの既定値を上書きする。
    /// Normal velocity (optional, 0-127). Overrides the default for the `x` (Normal) hit.
    pub velocity_normal: Option<u8>,
    /// アクセントベロシティ（オプション、0-127）。`X`（Accent）ヒットの既定値を上書きする。
    /// Accent velocity (optional, 0-127). Overrides the default for the `X` (Accent) hit.
    pub velocity_accent: Option<u8>,
    /// ゴーストベロシティ（オプション、0-127）。`o`（Ghost）ヒットの既定値を上書きする。
    /// Ghost velocity (optional, 0-127). Overrides the default for the `o` (Ghost) hit.
    pub velocity_ghost: Option<u8>,
    /// 未解決変数参照（§6 変数展開）
    /// Unresolved variable references (§6 variable expansion)
    pub unresolved: UnresolvedKitInstrumentVarRefs,
}

/// キット定義（ドラムキット等の複数インストゥルメントのグループ）
/// Kit definition (a group of multiple instruments such as a drum kit)
#[derive(Debug, Clone, PartialEq)]
pub struct KitDef {
    /// キット名
    /// Kit name
    pub name: String,
    /// 割り当てデバイス名
    /// Assigned device name
    pub device: String,
    /// キット内インストゥルメントのリスト
    /// List of instruments within the kit
    pub instruments: Vec<KitInstrument>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::keyword::assert_keywords;

    /// 綴りと順序、綴りからの逆引きを確かめる。
    /// Checks the spellings, their order, and the reverse lookup.
    #[test]
    fn kit_keyword_spellings() {
        assert_keywords::<KitKeyword>(&["device"]);
    }

    /// 綴りと順序、綴りからの逆引きを確かめる。
    /// Checks the spellings, their order, and the reverse lookup.
    #[test]
    fn kit_instrument_keyword_spellings() {
        assert_keywords::<KitInstrumentKeyword>(&[
            "channel",
            "note",
            "gate_normal",
            "gate_staccato",
            "velocity_normal",
            "velocity_accent",
            "velocity_ghost",
        ]);
    }
}
