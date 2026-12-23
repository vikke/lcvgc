//! アルペジオ関連の AST 型（方向・設定）。
//! Arpeggio-related AST types (direction and settings).

use crate::ast::keyword::keyword_enum;

keyword_enum! {
    /// 音程 clip の行内で使うキーワード
    /// Keywords used within the lines of a pitched clip
    pub enum PitchedClipKeyword {
        /// アルペジオ指定 `arp(方向, 音価)`
        /// Arpeggio specification `arp(direction, step)`
        Arp => "arp", reserved: true, "アルペジオ";
    }
}

keyword_enum! {
    /// アルペジオの方向を表す列挙型（補完の表示順）
    /// Enum representing the direction of an arpeggio, in completion order
    pub enum ArpeggioDirection {
        /// 上昇
        /// Ascending
        Up => "up", reserved: false, "上昇";
        /// 下降
        /// Descending
        Down => "down", reserved: false, "下降";
        /// 上昇→下降の往復
        /// Ascending then descending (ping-pong)
        UpDown => "updown", reserved: false, "上昇→下降";
        /// ランダム順
        /// Random order
        Random => "random", reserved: false, "ランダム";
    }
}

/// アルペジオ設定（方向と任意の音価）
/// Arpeggio settings (direction and optional per-step duration)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arpeggio {
    /// アルペジオの方向
    /// Direction of the arpeggio
    pub direction: ArpeggioDirection,
    /// 1音あたりの音価（例: 16 = 16分音符）。`None` の場合は和音側の duration を採用する。
    /// Per-step duration (e.g. 16 = sixteenth note). When `None` the chord-side
    /// duration is used as the per-step duration.
    pub resolution: Option<u16>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::keyword::assert_keywords;

    /// 綴りと順序、綴りからの逆引きを確かめる。
    /// Checks the spellings, their order, and the reverse lookup.
    #[test]
    fn pitched_clip_keyword_spellings() {
        assert_keywords::<PitchedClipKeyword>(&["arp"]);
    }

    /// 綴りと順序、綴りからの逆引きを確かめる。
    /// Checks the spellings, their order, and the reverse lookup.
    #[test]
    fn arpeggio_direction_spellings() {
        assert_keywords::<ArpeggioDirection>(&["up", "down", "updown", "random"]);
    }
}
