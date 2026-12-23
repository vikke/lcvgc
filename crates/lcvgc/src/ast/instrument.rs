use crate::ast::keyword::keyword_enum;
use crate::ast::unresolved::UnresolvedVarRefs;
use crate::ast::var::VarDef;
use crate::ast::TopLevelKeyword;
use crate::domain::channel::MidiChannel;
use crate::domain::pitch::NoteName;

/// `velocity_normal` / `velocity_accent` / `velocity_ghost` を予約語にするか。
/// 3 語をまとめて切り替えるため 1 か所で決める。
/// Whether `velocity_normal` / `velocity_accent` / `velocity_ghost` are reserved.
/// Decided in one place so that the three words switch together.
const VELOCITY_KEYWORDS_RESERVED: bool = false;

keyword_enum! {
    /// instrument 本体のキーワード（補完の表示順）
    /// Keywords in an instrument body, in completion order
    pub enum InstrumentKeyword {
        /// 使用する device の参照
        /// Reference to the device to use
        Device => TopLevelKeyword::Device.keyword(),
            reserved: TopLevelKeyword::Device.is_reserved(),
            "MIDIデバイス参照";
        /// MIDI チャンネル
        /// MIDI channel
        Channel => "channel", reserved: true, "MIDIチャンネル (1-16)";
        /// 常に鳴らす固定ノート
        /// Fixed note to always play
        Note => "note", reserved: true, "固定ノート (ドラム用)";
        /// 通常の Gate 比率
        /// Normal gate ratio
        GateNormal => "gate_normal", reserved: true, "通常Gate比率 (%)";
        /// スタッカートの Gate 比率
        /// Staccato gate ratio
        GateStaccato => "gate_staccato", reserved: true, "スタッカートGate比率 (%)";
        /// 通常ベロシティ
        /// Normal velocity
        VelocityNormal => "velocity_normal",
            reserved: VELOCITY_KEYWORDS_RESERVED,
            "通常ベロシティ (0-127)";
        /// アクセントベロシティ
        /// Accent velocity
        VelocityAccent => "velocity_accent",
            reserved: VELOCITY_KEYWORDS_RESERVED,
            "アクセントベロシティ (0-127)";
        /// ゴーストベロシティ
        /// Ghost velocity
        VelocityGhost => "velocity_ghost",
            reserved: VELOCITY_KEYWORDS_RESERVED,
            "ゴーストベロシティ (0-127)";
        /// CC の別名の定義
        /// CC alias definition
        Cc => "cc", reserved: true, "CCマッピング (エイリアス CC番号)";
        /// ブロック内のローカル変数定義
        /// Local variable definition in the block
        Var => TopLevelKeyword::Var.keyword(),
            reserved: TopLevelKeyword::Var.is_reserved(),
            "ローカル変数定義";
    }
}

/// CCパラメータのエイリアスマッピング
/// CC parameter alias mapping
#[derive(Debug, Clone, PartialEq)]
pub struct CcMapping {
    /// エイリアス名
    /// Alias name
    pub alias: String,
    /// CCナンバー (0-127)
    /// CC number (0-127)
    pub cc_number: u8,
    /// CCナンバーの変数参照（未解決時に使用）
    /// Variable reference for CC number (used when unresolved)
    pub cc_number_ref: Option<String>,
}

/// インストゥルメントのデフォルトノート指定
/// Default note specification for an instrument
#[derive(Debug, Clone, PartialEq)]
pub struct InstrumentNote {
    /// 音名
    /// Note name
    pub name: NoteName,
    /// オクターブ
    /// Octave
    pub octave: u8,
}

/// インストゥルメント定義
/// Instrument definition
#[derive(Debug, Clone, PartialEq)]
pub struct InstrumentDef {
    /// インストゥルメント名
    /// Instrument name
    pub name: String,
    /// 割り当てデバイス名
    /// Assigned device name
    pub device: String,
    /// MIDIチャンネル
    /// MIDI channel
    pub channel: MidiChannel,
    /// デフォルトノート（オプション）
    /// Default note (optional)
    pub note: Option<InstrumentNote>,
    /// 通常ゲート値（オプション、0-127）
    /// Normal gate value (optional, 0-127)
    pub gate_normal: Option<u8>,
    /// スタッカートゲート値（オプション、0-127）
    /// Staccato gate value (optional, 0-127)
    pub gate_staccato: Option<u8>,
    /// 通常ベロシティ（オプション、0-127）。音程楽器では `vN` 未指定ノートの既定値、
    /// ドラムでは `x`（Normal）の既定値として使われる。
    /// Normal velocity (optional, 0-127). Used as the default for pitched notes
    /// without a `vN` suffix, and for the `x` (Normal) drum hit.
    pub velocity_normal: Option<u8>,
    /// アクセントベロシティ（オプション、0-127）。ドラムの `X`（Accent）の既定値を上書きする。
    /// Accent velocity (optional, 0-127). Overrides the default for the `X` (Accent) drum hit.
    pub velocity_accent: Option<u8>,
    /// ゴーストベロシティ（オプション、0-127）。ドラムの `o`（Ghost）の既定値を上書きする。
    /// Ghost velocity (optional, 0-127). Overrides the default for the `o` (Ghost) drum hit.
    pub velocity_ghost: Option<u8>,
    /// CCマッピングのリスト
    /// List of CC mappings
    pub cc_mappings: Vec<CcMapping>,
    /// ブロック内ローカル変数定義（§6.1 ブロックスコープ）
    /// Local variable definitions within the block (§6.1 block scope)
    pub local_vars: Vec<VarDef>,
    /// 未解決変数参照（§6 変数展開）
    /// Unresolved variable references (§6 variable expansion)
    pub unresolved: UnresolvedVarRefs,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::keyword::assert_keywords;

    /// 綴りと順序、綴りからの逆引きを確かめる。
    /// Checks the spellings, their order, and the reverse lookup.
    #[test]
    fn instrument_keyword_spellings() {
        assert_keywords::<InstrumentKeyword>(&[
            "device",
            "channel",
            "note",
            "gate_normal",
            "gate_staccato",
            "velocity_normal",
            "velocity_accent",
            "velocity_ghost",
            "cc",
            "var",
        ]);
    }
}
