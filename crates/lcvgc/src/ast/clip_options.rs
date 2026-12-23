//! クリップオプションの AST 型。
//! Clip-option AST type.

use crate::ast::keyword::keyword_enum;
use crate::ast::scale::ScaleDef;
use crate::ast::TopLevelKeyword;

keyword_enum! {
    /// clip の `[...]` で語として書くオプション（補完の表示順）
    /// Clip options written as a word in `[...]`, in completion order
    pub enum ClipOptionKeyword {
        /// 小節数 `[bars N]`
        /// Number of bars `[bars N]`
        Bars => "bars", reserved: true, "小節数";
        /// 拍子 `[time N/M]`
        /// Time signature `[time N/M]`
        Time => "time", reserved: true, "拍子 (例: 3/4)";
        /// スケール `[scale ROOT_TYPE]`
        /// Scale `[scale ROOT_TYPE]`
        Scale => TopLevelKeyword::Scale.keyword(),
            reserved: TopLevelKeyword::Scale.is_reserved(),
            "スケール指定";
    }
}

keyword_enum! {
    /// clip の `[...]` に並べるオクターブシフトの記号。識別子ではないので語として読めない
    /// Octave-shift symbols listed in the `[...]` of a clip; not identifiers, so they
    /// cannot be read as words
    pub enum OctaveShiftToken {
        /// 1 オクターブ上げる
        /// One octave up
        Up => ">>", reserved: false, "1オクターブ上げる";
        /// 1 オクターブ下げる
        /// One octave down
        Down => "<<", reserved: false, "1オクターブ下げる";
    }
}

/// クリップに付与できるオプション群を保持する構造体。
/// `[bars N]`、`[time N/N]`、`[scale ROOT_TYPE]` の各指定を格納する。
///
/// A struct that holds clip-level options.
/// Stores `[bars N]`, `[time N/N]`, and `[scale ROOT_TYPE]` specifications.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClipOptions {
    /// 小節数の指定（例: `[bars 4]`）。
    ///
    /// Number of bars (e.g. `[bars 4]`).
    pub bars: Option<u32>,
    /// 拍子の指定（分子, 分母）（例: `[time 3/4]`）。
    ///
    /// Time signature as (numerator, denominator) (e.g. `[time 3/4]`).
    pub time_sig: Option<(u8, u8)>,
    /// スケールの指定（例: `[scale c_minor]`）。
    ///
    /// Scale specification (e.g. `[scale c_minor]`).
    pub scale: Option<ScaleDef>,
    /// オクターブシフト量（例: `[>>]` で +1、`[<<]` で -1、`[>> >>]` で +2）。
    /// clip 全体のピッチを 12 半音単位で上下させる。`>>` と `<<` は合算される。
    /// 既定値 0（シフトなし）。ピッチド clip にのみ効果がある。
    ///
    /// Octave shift amount (e.g. `[>>]` is +1, `[<<]` is -1, `[>> >>]` is +2).
    /// Transposes the whole clip in 12-semitone steps. `>>` and `<<` accumulate.
    /// Defaults to 0 (no shift). Only affects pitched clips.
    pub octave_shift: i8,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::keyword::assert_keywords;

    /// 綴りと順序、綴りからの逆引きを確かめる。
    /// Checks the spellings, their order, and the reverse lookup.
    #[test]
    fn clip_option_keyword_spellings() {
        assert_keywords::<ClipOptionKeyword>(&["bars", "time", "scale"]);
    }

    /// 綴りと順序、綴りからの逆引きを確かめる。
    /// Checks the spellings, their order, and the reverse lookup.
    #[test]
    fn octave_shift_token_spellings() {
        assert_keywords::<OctaveShiftToken>(&[">>", "<<"]);
    }
}
