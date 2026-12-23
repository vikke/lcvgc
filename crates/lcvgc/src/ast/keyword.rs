//! DSL キーワードの定義基盤。
//!
//! キーワードの綴り・予約語かどうか・説明文は、`keyword_enum!` で宣言する enum に
//! だけ書く。パーサ・補完・予約語の判定は全てこの enum から導く。enum は
//! キーワードを書ける文脈（トップレベル、device 本体など）ごとに分け、その文脈の
//! AST 型と同じファイルに置く。
//!
//! キーワードを追加・変更するとき:
//! - 該当する文脈の enum に variant を 1 つ足す（`ALL` への追加漏れは起きない）
//! - 複数の文脈に出る語は、綴りの文字列を 1 か所だけに書き、他の enum からは
//!   `TopLevelKeyword::Tempo.keyword()` のように委譲する
//! - enum を新設したら `all_keywords` の列挙に加える
//! - チュートリアルの説明か例文を、`parser/*.rs` の `DOCS` に足す（忘れるとテストが失敗する）
//!
//! Foundation of the DSL keyword definitions.
//!
//! The spelling, reservedness, and description of a keyword are written only in
//! an enum declared with `keyword_enum!`. The parser, completion, and the
//! reserved-word check all derive from those enums. There is one enum per
//! context (top level, device body, ...), placed next to the AST type of that
//! context.
//!
//! When adding or changing a keyword:
//! - add one variant to the enum of the context (`ALL` cannot miss it)
//! - write the spelling literal of a word shared by several contexts only once
//!   and delegate from the others, e.g. `TopLevelKeyword::Tempo.keyword()`
//! - list a newly created enum in `all_keywords`
//! - add a tutorial description or example to `DOCS` in `parser/*.rs` (a test fails if
//!   it is missing)

use std::sync::LazyLock;

use super::clip_arpeggio::{ArpeggioDirection, PitchedClipKeyword};
use super::clip_drum::DrumClipKeyword;
use super::clip_options::{ClipOptionKeyword, OctaveShiftToken};
use super::device::DeviceKeyword;
use super::instrument::InstrumentKeyword;
use super::kit::{KitInstrumentKeyword, KitKeyword};
use super::playback::{PlayTargetKeyword, RepeatKeyword};
use super::scale::ScaleType;
use super::scene::SceneKeyword;
use super::TopLevelKeyword;

/// `keyword_enum!` で宣言した enum を、型を問わず扱うための trait。
///
/// 各 enum は同名の固有メソッドも持つので、具体的な型を使う側は import しなくてよい。
///
/// Trait for handling any enum declared with `keyword_enum!` generically.
///
/// Every enum also has inherent methods of the same names, so code using a
/// concrete enum does not need to import this trait.
pub trait Keyword: Copy + 'static {
    /// 全 variant を宣言順に返す。
    /// Returns all variants in declaration order.
    fn all() -> &'static [Self];

    /// DSL 上の綴りを返す。
    /// Returns the DSL spelling.
    fn keyword(self) -> &'static str;

    /// 変数名に使えない予約語なら `true` を返す。
    /// Returns `true` if the keyword is reserved, i.e. cannot name a variable.
    fn is_reserved(self) -> bool;

    /// 綴りから variant を引く。完全一致のみ受け付ける。
    /// Looks up a variant by its spelling. Only exact matches are accepted.
    fn from_keyword(keyword: &str) -> Option<Self>;
}

/// キーワードの enum を宣言する。
///
/// variant ごとに `名前 => 綴り, reserved: 予約語か, 説明文;` を書く。3 つとも定数式で、
/// 他の enum への委譲（`Other::X.keyword()` など）も書ける。説明文は補完の `detail` に使う。
///
/// 生成するもの: enum 本体（`Debug, Clone, Copy, PartialEq, Eq`）、宣言順の配列 `ALL`、
/// `keyword()`、`is_reserved()`、`description()`、`from_keyword()`、[`Keyword`] の実装。
///
/// Declares a keyword enum.
///
/// Each variant is written as `Name => spelling, reserved: bool, description;`.
/// All three are constant expressions and may delegate to another enum (e.g.
/// `Other::X.keyword()`). The description is used as the completion `detail`.
///
/// Generates the enum (`Debug, Clone, Copy, PartialEq, Eq`), the array `ALL` in
/// declaration order, `keyword()`, `is_reserved()`, `description()`,
/// `from_keyword()`, and the [`Keyword`] implementation.
///
/// # Examples
/// ```text
/// keyword_enum! {
///     /// device 本体のキーワード
///     /// Keywords in a device body
///     pub enum DeviceKeyword {
///         /// 出力ポート
///         /// Output port
///         Port => "port", reserved: true, "MIDIポート名";
///     }
/// }
/// ```
macro_rules! keyword_enum {
    (
        $(#[$enum_meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident => $spelling:expr, reserved: $reserved:expr, $description:expr;
            )+
        }
    ) => {
        $(#[$enum_meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant,
            )+
        }

        impl $name {
            /// 全 variant（宣言順）。パーサと補完で共用する。
            /// All variants in declaration order, shared by the parser and completion.
            pub const ALL: [$name; [$($name::$variant),+].len()] = [$($name::$variant),+];

            /// DSL 上の綴りを返す。
            /// Returns the DSL spelling.
            pub const fn keyword(self) -> &'static str {
                match self {
                    $($name::$variant => $spelling,)+
                }
            }

            /// 変数名に使えない予約語なら `true` を返す。
            /// Returns `true` if the keyword is reserved, i.e. cannot name a variable.
            pub const fn is_reserved(self) -> bool {
                match self {
                    $($name::$variant => $reserved,)+
                }
            }

            /// 日本語の説明文（補完の `detail` 用）を返す。
            /// Returns the Japanese description, used as the completion `detail`.
            pub const fn description(self) -> &'static str {
                match self {
                    $($name::$variant => $description,)+
                }
            }

            /// 綴りから variant を引く。完全一致のみ受け付ける。
            /// Looks up a variant by its spelling. Only exact matches are accepted.
            ///
            /// # Arguments
            /// * `keyword` - キーワードの綴り / Keyword spelling
            ///
            /// # Returns
            /// 一致する variant。未知の綴りなら `None`
            /// The matching variant, or `None` for an unknown spelling
            pub fn from_keyword(keyword: &str) -> Option<$name> {
                $name::ALL.into_iter().find(|k| k.keyword() == keyword)
            }
        }

        impl $crate::ast::keyword::Keyword for $name {
            fn all() -> &'static [Self] {
                &$name::ALL
            }

            fn keyword(self) -> &'static str {
                $name::keyword(self)
            }

            fn is_reserved(self) -> bool {
                $name::is_reserved(self)
            }

            fn from_keyword(keyword: &str) -> Option<Self> {
                $name::from_keyword(keyword)
            }
        }
    };
}
pub(crate) use keyword_enum;

/// 1 つの enum の全キーワードを (綴り, 予約語か) の列にする。
/// Lists every keyword of one enum as (spelling, reserved).
fn entries<K: Keyword>() -> Vec<(&'static str, bool)> {
    K::all()
        .iter()
        .map(|k| (k.keyword(), k.is_reserved()))
        .collect()
}

/// 全ての enum のキーワードを (綴り, 予約語か) の列にする。
///
/// キーワードの enum を新設したらここに加える。加え忘れると、その enum の
/// `reserved: true` が予約語の判定に反映されない。
///
/// Lists the keywords of every enum as (spelling, reserved).
///
/// Add newly created keyword enums here; otherwise their `reserved: true` has no
/// effect on the reserved-word check.
///
/// # Returns
/// 複数の文脈に出る語は、その数だけ重複して現れる
/// Words shared by several contexts appear once per context
pub(crate) fn all_keywords() -> Vec<(&'static str, bool)> {
    [
        entries::<TopLevelKeyword>(),
        entries::<DeviceKeyword>(),
        entries::<InstrumentKeyword>(),
        entries::<KitKeyword>(),
        entries::<KitInstrumentKeyword>(),
        entries::<DrumClipKeyword>(),
        entries::<PitchedClipKeyword>(),
        entries::<ArpeggioDirection>(),
        entries::<ClipOptionKeyword>(),
        entries::<OctaveShiftToken>(),
        entries::<RepeatKeyword>(),
        entries::<PlayTargetKeyword>(),
        entries::<SceneKeyword>(),
        entries::<ScaleType>(),
    ]
    .concat()
}

/// 予約語（変数名に使えない語）の一覧を返す。
/// Returns the reserved keywords, i.e. words that cannot name a variable.
///
/// # Returns
/// 辞書順で重複の無い一覧。初回の呼び出し時に全 enum から作る
/// Sorted list without duplicates, built from all enums on the first call
pub fn reserved_keywords() -> &'static [&'static str] {
    static RESERVED: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
        let mut words: Vec<&'static str> = all_keywords()
            .into_iter()
            .filter_map(|(word, reserved)| reserved.then_some(word))
            .collect();
        words.sort_unstable();
        words.dedup();
        words
    });
    &RESERVED
}

/// テスト用: enum の綴りと順序が期待どおりで、綴りから元の variant に戻せることを確かめる。
/// Test helper: asserts the spellings and their order, and that every spelling
/// maps back to its variant.
///
/// # Arguments
/// * `expected` - 宣言順の綴り / Spellings in declaration order
///
/// # Panics
/// 綴りや順序が異なる場合、往復できない場合、部分一致や未知の語を受け付けた場合
/// If the spellings or order differ, a spelling does not round-trip, or a
/// partial or unknown word is accepted
#[cfg(test)]
pub(crate) fn assert_keywords<K>(expected: &[&str])
where
    K: Keyword + PartialEq + std::fmt::Debug,
{
    let spellings: Vec<&str> = K::all().iter().map(|k| k.keyword()).collect();
    assert_eq!(spellings, expected);
    for k in K::all() {
        let spelling = k.keyword();
        assert_eq!(K::from_keyword(spelling), Some(*k));
        assert_eq!(K::from_keyword(&format!("{spelling}x")), None);
        assert_eq!(K::from_keyword(&format!(" {spelling}")), None);
    }
    assert_eq!(K::from_keyword(""), None);
    assert_eq!(K::from_keyword("unknown"), None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// 予約語の一覧は辞書順で重複が無い。
    /// The reserved keywords are sorted and free of duplicates.
    #[test]
    fn reserved_keywords_are_sorted_and_unique() {
        assert!(reserved_keywords().windows(2).all(|w| w[0] < w[1]));
    }

    /// 同じ綴りは、どの enum でも予約語かどうかが一致する。
    /// The same spelling has the same reservedness in every enum.
    #[test]
    fn same_spelling_has_same_reservedness() {
        let mut seen: HashMap<&str, bool> = HashMap::new();
        for (word, reserved) in all_keywords() {
            assert_eq!(*seen.entry(word).or_insert(reserved), reserved, "{word}");
        }
    }
}
