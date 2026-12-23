//! キーワード補完の出力を固定するテスト。
//!
//! カーソル位置の文脈判定（`determine_completion_context`）と候補の生成
//! （`build_completion_items`）を通した結果を、(label, detail, kind, sort_text) の並びで
//! 固定する。内部の `CompletionContext` の形には依存しない。
//! `手順2-Dで変更` と注記した箇所は現状の値で、後の手順で意図して変える。
//!
//! Tests pinning the keyword completion output.
//!
//! They pin the ordered (label, detail, kind, sort_text) list obtained through
//! context detection (`determine_completion_context`) and item generation
//! (`build_completion_items`), without depending on the shape of the internal
//! `CompletionContext`. Places marked `changes in step 2-D` hold the current
//! values and will be changed on purpose in a later step.

use lcvgc::engine::registry::Registry;
use lcvgc::lsp::completion::CompletionKind::{self, Identifier, Keyword};
use lcvgc::lsp::context::{build_completion_items, determine_completion_context};
use lcvgc::parser::parse_source;

/// 補完候補 1 件: (label, detail, kind, sort_text)。
/// One completion item: (label, detail, kind, sort_text).
type Item = (String, Option<String>, CompletionKind, Option<String>);

/// カーソル位置を表す印。DSL には現れない文字を使う。
/// Cursor marker; a character that never appears in the DSL.
const CURSOR: char = '‸';

/// 各種の名前を 1 つずつ持つレジストリの元になる DSL。
/// DSL source of a registry holding one name of each kind.
const DEFINITIONS: &str = "\
device my_dev { port P }
instrument my_inst { device my_dev channel 1 }
kit my_kit { device my_dev bd { channel 10, note c2 } }
clip my_clip { my_inst c:3:4 }
scene my_scene { my_clip }
session my_session { my_scene }
";

/// トップレベルの補完候補（順序も固定する）。
/// Top-level candidates, in order.
const TOP_LEVEL: [&str; 16] = [
    "device",
    "instrument",
    "kit",
    "clip",
    "scene",
    "session",
    "tempo",
    "scale",
    "var",
    "include",
    "play",
    "stop",
    "pause",
    "resume",
    "mute",
    "unmute",
];

/// clip の `[` の後の候補。
/// Candidates after `[` of a clip.
const BARS: (&str, &str) = ("bars", "小節数");
const TIME: (&str, &str) = ("time", "拍子 (例: 3/4)");
const SCALE: (&str, &str) = ("scale", "スケール指定");

/// カーソル印を含むソースの、カーソル位置での補完候補を返す。
/// Returns the completion items at the cursor marker in the source.
///
/// # Arguments
/// * `marked` - `CURSOR` をちょうど 1 つ含む DSL ソース / DSL source with exactly one `CURSOR`
///
/// # Returns
/// 表示順の補完候補 / Completion items in display order
fn complete(marked: &str) -> Vec<Item> {
    let offset = marked.find(CURSOR).expect("cursor marker");
    let source = marked.replace(CURSOR, "");

    let mut registry = Registry::new();
    for block in parse_source(DEFINITIONS).expect("definitions parse").1 {
        registry.register_block(block);
    }

    let context = determine_completion_context(&source, offset);
    build_completion_items(&context, &registry)
        .into_iter()
        .map(|i| (i.label, i.detail, i.kind, i.sort_text))
        .collect()
}

/// `detail` 付きの候補を作る（`sort_text` は無し）。
/// Builds an item with a `detail` and no `sort_text`.
fn item((label, detail): (&str, &str), kind: CompletionKind) -> Item {
    (label.to_string(), Some(detail.to_string()), kind, None)
}

/// キーワード候補の並びを作る。
/// Builds a list of keyword items.
fn keywords(pairs: &[(&str, &str)]) -> Vec<Item> {
    pairs.iter().map(|p| item(*p, Keyword)).collect()
}

/// トップレベルの候補の並びを作る（`detail` は無し）。
/// Builds the top-level items, which have no `detail`.
fn top_level() -> Vec<Item> {
    TOP_LEVEL
        .iter()
        .map(|k| (k.to_string(), None, Keyword, None))
        .collect()
}

/// 全ての位置で補完候補が `expected` と一致することを確かめる。
/// Asserts that every position yields `expected`.
fn assert_completion(positions: &[&str], expected: &[Item]) {
    for marked in positions {
        assert_eq!(complete(marked), expected, "{marked:?}");
    }
}

/// ブロックの外で語を書き始める位置では、トップレベルのキーワードを出す。
/// The start of a word outside any block offers the top-level keywords.
#[test]
fn top_level_keywords() {
    assert_completion(
        &[
            "‸",
            "de‸",
            "clip‸",
            "play‸",
            "tempo 120\n‸",
            "foo ‸",
            "devices ‸",
        ],
        &top_level(),
    );
    // 閉じたブロックの後 / After a closed block
    assert_completion(&["scene s { a }\n‸"], &top_level());
}

/// 名前や数値を書く位置では候補を出さない。
/// No candidates where a name or a number is expected.
#[test]
fn positions_without_candidates() {
    assert_completion(
        &[
            "device ‸",
            "instrument ‸",
            "kit ‸",
            "clip ‸",
            "scene ‸",
            "session ‸",
            "tempo ‸",
            "var ‸",
            "include ‸",
            "clip c ‸",
            "clip c [bars 4] ‸",
            "instrument i {\n  channel ‸",
            "instrument i {\n  gate_normal ‸",
            "instrument i {\n  gate_staccato ‸",
            "instrument i {\n  velocity_normal ‸",
            "instrument i {\n  velocity_accent ‸",
            "instrument i {\n  velocity_ghost ‸",
            "instrument i {\n  cc ‸",
            "instrument i {\n  var ‸",
            "clip c {\n  use k\n  resolution ‸",
            "scene s {\n  tempo ‸",
        ],
        &[],
    );
}

/// kit 内の楽器の `{ }` では、囲むブロックを判別できずトップレベルの候補が出る。
/// Inside the `{ }` of a kit instrument the enclosing block is not recognized,
/// so the top-level candidates appear.
#[test]
fn kit_instrument_body_falls_back_to_top_level() {
    assert_completion(
        &["kit k {\n  bd { ch‸", "kit k {\n  bd {\n    ‸"],
        &top_level(),
    );
}

/// device 本体のキーワード。
/// Keywords in a device body.
#[test]
fn device_body() {
    assert_completion(
        &[
            "device d {\n  ‸",
            "device d {\n  po‸",
            "device d {\n  port‸",
            "device d {\n  transport ‸",
        ],
        &keywords(&[
            ("port", "MIDIポート名"),
            (
                "transport",
                "MIDI System Real-Time (Start/Stop) 送出の有効化 (true|false, 既定: true)",
            ),
        ]),
    );
}

/// instrument 本体のキーワード。
/// Keywords in an instrument body.
#[test]
fn instrument_body() {
    assert_completion(
        &[
            "instrument i {\n  ‸",
            "instrument i {\n  ch‸",
            "instrument i {\n  channel‸",
            "instrument i {\n  foo ‸",
        ],
        &keywords(&[
            ("device", "MIDIデバイス参照"),
            ("channel", "MIDIチャンネル (1-16)"),
            ("note", "固定ノート (ドラム用)"),
            ("gate_normal", "通常Gate比率 (%)"),
            ("gate_staccato", "スタッカートGate比率 (%)"),
            ("velocity_normal", "通常ベロシティ (0-127)"),
            ("velocity_accent", "アクセントベロシティ (0-127)"),
            ("velocity_ghost", "ゴーストベロシティ (0-127)"),
            ("cc", "CCマッピング (エイリアス CC番号)"),
            ("var", "ローカル変数定義"),
        ]),
    );
}

/// `device ` の後は定義済みの device 名。
/// Defined device names follow `device `.
#[test]
fn device_names_after_device() {
    assert_completion(
        &["instrument i {\n  device ‸", "kit k {\n  device ‸"],
        &[item(("my_dev", "device"), Identifier)],
    );
}

/// kit 本体のキーワード。
/// Keywords in a kit body.
#[test]
fn kit_body() {
    assert_completion(
        &["kit k {\n  ‸", "kit k {\n  de‸"],
        &keywords(&[("device", "MIDIデバイス参照")]),
    );
}

/// ドラム clip 本体のキーワードと kit の楽器名、`use ` の後の kit 名。
/// Drum clip keywords and kit instruments; kit names after `use `.
#[test]
fn drum_clip_body() {
    let mut expected = keywords(&[
        ("use", "ドラムキット参照"),
        ("resolution", "ステップ解像度 (例: 16)"),
    ]);
    expected.push(item(("bd", "kit instrument (ch10)"), Identifier));
    assert_completion(
        &[
            "clip c {\n  use my_kit\n  ‸",
            "clip c {\n  use my_kit\n  re‸",
        ],
        &expected,
    );
    assert_completion(
        &["clip c {\n  use ‸"],
        &[item(("my_kit", "kit"), Identifier)],
    );
}

/// scene 本体は clip 名とキーワード。
/// Clip names and keywords in a scene body.
#[test]
fn scene_body() {
    let mut expected = vec![item(("my_clip", "clip"), Identifier)];
    expected.extend(keywords(&[
        ("tempo", "テンポ変化 (絶対値 or +N)"),
        ("mute", "§8.6: 続く clip 行を初期 mute 状態でロード"),
    ]));
    assert_completion(
        &["scene s {\n  ‸", "scene s {\n  te‸", "scene s {\n  mute ‸"],
        &expected,
    );
}

/// session 本体は scene 名、`[` の後は繰り返し指定。
/// Scene names in a session body; repeat options after `[`.
#[test]
fn session_body_and_entry_options() {
    assert_completion(
        &["session s {\n  ‸", "session s {\n  v [loop] ‸"],
        &[item(("my_scene", "scene"), Identifier)],
    );
    assert_completion(
        &["session s {\n  v [‸", "session s {\n  v [re‸"],
        &keywords(&[("repeat", "繰り返し回数"), ("loop", "無限ループ")]),
    );
}

/// `play ` の後は scene 名と `session`、`play session ` の後は session 名。
/// Scene names and `session` after `play `; session names after `play session `.
#[test]
fn play_targets() {
    let mut expected = vec![item(("my_scene", "scene"), Identifier)];
    expected.extend(keywords(&[("session", "セッション再生")]));
    assert_completion(&["play ‸", "play se‸", "play session‸"], &expected);
    assert_completion(
        &["play session ‸", "play session my‸"],
        &[item(("my_session", "session"), Identifier)],
    );
}

/// `stop ` の後は、現状では clip 名。
/// Clip names currently follow `stop `.
#[test]
fn stop_targets() {
    assert_completion(&["stop ‸"], &[item(("my_clip", "clip"), Identifier)]);
}

/// `手順2-Dで変更`: 現状はトップレベルのキーワードを出す。
/// `changes in step 2-D`: currently yields the top-level keywords.
#[test]
fn mute_and_pause_targets() {
    assert_completion(&["mute ‸", "unmute ‸", "pause ‸", "resume ‸"], &top_level());
}

/// `arp(` の後は方向。
/// Directions follow `arp(`.
#[test]
fn arpeggio_direction() {
    assert_completion(
        &[
            "clip c {\n  my_inst cm7 arp(‸",
            "clip c {\n  my_inst cm7 arp(up‸",
        ],
        &keywords(&[
            ("up", "上昇"),
            ("down", "下降"),
            ("updown", "上昇→下降"),
            ("random", "ランダム"),
        ]),
    );
}

/// `手順2-Dで変更`: 現状は `>>` / `<<` を出さない。
/// `changes in step 2-D`: currently `>>` / `<<` are not offered.
#[test]
fn clip_options() {
    assert_completion(
        &[
            "clip c [‸",
            "clip c [ba‸",
            "clip c [bars ‸",
            "clip c [>>] [‸",
            "clip c [foo 1] [‸",
        ],
        &keywords(&[BARS, TIME, SCALE]),
    );
    assert_completion(&["clip c [bars 4] [‸"], &keywords(&[TIME, SCALE]));
    assert_completion(&["clip c [time 3/4] [‸"], &keywords(&[BARS, SCALE]));
    assert_completion(&["clip c [scale c_minor] [‸"], &keywords(&[BARS, TIME]));
    assert_completion(&["clip c [bars 4] [time 3/4] [scale c_minor] [‸"], &[]);
}

/// 音名 1 つ分（9 種）の並びと、全体の件数を固定する。
/// Pins the 9 items of one root note and the total count.
#[test]
fn scale_types() {
    let expected: Vec<Item> = [
        ("c_major", "C メジャー"),
        ("c_minor", "C ナチュラルマイナー"),
        ("c_harmonic_minor", "C ハーモニックマイナー"),
        ("c_melodic_minor", "C メロディックマイナー"),
        ("c_dorian", "C ドリアン"),
        ("c_phrygian", "C フリジアン"),
        ("c_lydian", "C リディアン"),
        ("c_mixolydian", "C ミクソリディアン"),
        ("c_locrian", "C ロクリアン"),
    ]
    .iter()
    .enumerate()
    .map(|(i, (label, detail))| {
        (
            label.to_string(),
            Some(detail.to_string()),
            Keyword,
            Some(format!("00_{i:02}")),
        )
    })
    .collect();

    for marked in ["scale ‸", "clip c [scale ‸"] {
        let items = complete(marked);
        assert_eq!(items.len(), 153, "{marked:?}");
        assert_eq!(items[..9], expected, "{marked:?}");
    }
}
