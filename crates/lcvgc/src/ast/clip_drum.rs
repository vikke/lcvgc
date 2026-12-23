use crate::ast::keyword::keyword_enum;

keyword_enum! {
    /// ドラム clip 本体のキーワード（補完の表示順）
    /// Keywords in a drum clip body, in completion order
    pub enum DrumClipKeyword {
        /// 使用する kit の参照
        /// Reference to the kit to use
        Use => "use", reserved: true, "ドラムキット参照";
        /// 1 ステップの音価
        /// Note value of one step
        Resolution => "resolution", reserved: true, "ステップ解像度 (例: 16)";
    }
}

/// ドラムステップシーケンサーパターンのヒットシンボル
/// Hit symbol in a drum step sequencer pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitSymbol {
    /// `x` — 通常ヒット、ベロシティ100
    /// `x` — normal hit, velocity 100
    Normal,
    /// `X` — アクセントヒット、ベロシティ127
    /// `X` — accent hit, velocity 127
    Accent,
    /// `o` — ゴーストノート、ベロシティ40
    /// `o` — ghost note, velocity 40
    Ghost,
    /// `.` — 休符（無音）
    /// `.` — rest (silence)
    Rest,
}

/// ドラムクリップ内の単一インストゥルメント行
/// A single instrument row in a drum clip.
#[derive(Debug, Clone, PartialEq)]
pub struct DrumRow {
    /// インストゥルメント名
    /// Instrument name
    pub instrument: String,
    /// ヒットシンボルのリスト
    /// List of hit symbols
    pub hits: Vec<HitSymbol>,
    /// ステップごとの発音確率 0-100。`None`の場合は全ステップ100%
    /// Per-step firing probability 0-100. `None` means all steps are 100%.
    pub probability: Option<Vec<u8>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::keyword::assert_keywords;

    /// 綴りと順序、綴りからの逆引きを確かめる。
    /// Checks the spellings, their order, and the reverse lookup.
    #[test]
    fn drum_clip_keyword_spellings() {
        assert_keywords::<DrumClipKeyword>(&["use", "resolution"]);
    }
}
