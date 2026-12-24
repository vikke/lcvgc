//! キーワード補完の出力を固定するテスト。
//!
//! カーソル位置の文脈判定（`determine_completion_context`）と候補の生成
//! （`build_completion_items`）を通した結果を、(label, detail, kind, sort_text) の並びで
//! 固定する。内部の `CompletionContext` の形には依存しない。
//!
//! Tests pinning the keyword completion output.
//!
//! They pin the ordered (label, detail, kind, sort_text) list obtained through
//! context detection (`determine_completion_context`) and item generation
//! (`build_completion_items`), without depending on the shape of the internal
//! `CompletionContext`.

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
const OCTAVE_UP: (&str, &str) = (">>", "1オクターブ上げる");
const OCTAVE_DOWN: (&str, &str) = ("<<", "1オクターブ下げる");

/// カーソル印を含むソースの、カーソル位置での補完候補を返す。
/// Returns the completion items at the cursor marker in the source.
///
/// # Arguments
/// * `marked` - `CURSOR` をちょうど 1 つ含む DSL ソース / DSL source with exactly one `CURSOR`
///
/// # Returns
/// 表示順の補完候補 / Completion items in display order
fn complete(marked: &str) -> Vec<Item> {
    complete_with(DEFINITIONS, marked)
}

/// 指定した定義を登録した状態で、カーソル位置での補完候補を返す。
/// Returns the completion items at the cursor with the given definitions registered.
///
/// # Arguments
/// * `definitions` - レジストリに登録する DSL / DSL source to register
/// * `marked` - `CURSOR` をちょうど 1 つ含む DSL ソース / DSL source with exactly one `CURSOR`
///
/// # Returns
/// 表示順の補完候補 / Completion items in display order
fn complete_with(definitions: &str, marked: &str) -> Vec<Item> {
    let offset = marked.find(CURSOR).expect("cursor marker");
    let source = marked.replace(CURSOR, "");

    let mut registry = Registry::new();
    for block in parse_source(definitions).expect("definitions parse").1 {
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

/// kit 内の楽器の `{ }` では楽器のプロパティ。区切りは `,`・空白・改行のどれでもよい。
/// Instrument properties inside the `{ }` of a kit instrument, whichever separator
/// (`,`, whitespace or newline) is used.
#[test]
fn kit_instrument_body() {
    assert_completion(
        &[
            "kit k {\n  device d\n  bd { ‸",
            "kit k {\n  bd {‸",
            "kit k {\n  bd { ch‸",
            "kit k {\n  bd {\n    ‸",
            "kit k {\n  bd { channel 10, ‸",
            "kit k {\n  bd { channel 10,‸",
            "kit k {\n  bd { channel 10, no‸",
            "kit k {\n  bd { channel 10 ‸",
            "kit k {\n  bd {\n    channel 10\n    ‸",
            // コメント内の語や括弧は判定に影響しない
            // Words and braces in comments do not affect the result
            "kit k {\n  bd {\n    channel 10 // see note\n    ‸",
            "kit k {\n  bd {\n    channel 10, /* } note */ ‸",
            // 1 行で書いた kit
            // A kit written on a single line
            "kit k { device d bd { ‸",
            "kit k { device d bd { channel 10, note c2 } sd { ‸",
            // カーソルより後が続いていてもよい
            // Text may follow the cursor
            "kit k {\n  device d\n  bd { ‸ }\n}\n",
        ],
        &keywords(&[
            ("channel", "MIDIチャンネル (1-16)"),
            ("note", "固定ノート (ドラム用)"),
            ("gate_normal", "通常Gate比率 (%)"),
            ("gate_staccato", "スタッカートGate比率 (%)"),
            ("velocity_normal", "通常ベロシティ (0-127)"),
            ("velocity_accent", "アクセントベロシティ (0-127)"),
            ("velocity_ghost", "ゴーストベロシティ (0-127)"),
        ]),
    );
}

/// kit 内の楽器で数値を書く位置では候補を出さない。
/// No candidates where a number is expected in a kit instrument.
#[test]
fn kit_instrument_number_has_no_candidates() {
    assert_completion(
        &[
            "kit k {\n  bd { channel ‸",
            "kit k {\n  bd { channel 1‸",
            "kit k {\n  bd { channel 10, velocity_ghost ‸",
        ],
        &[],
    );
}

/// kit 内の楽器の `note ` の後は、instrument の `note ` の後と同じ音名。
/// After `note ` in a kit instrument, the same note names as in an instrument.
#[test]
fn kit_instrument_note_names() {
    let expected = complete("instrument i {\n  note ‸");
    assert!(!expected.is_empty());
    assert_completion(
        &[
            "kit k {\n  bd { note ‸",
            "kit k {\n  bd { channel 10, note c‸",
        ],
        &expected,
    );
}

/// 閉じていないブロックの後に書き始めたブロックでも、直近のブロックの候補を出す。
/// A block started after an unclosed one still gets its own candidates.
#[test]
fn block_after_unclosed_block() {
    assert_completion(
        &["device d {\n  port P\nkit k {\n  ‸"],
        &keywords(&[("device", "MIDIデバイス参照")]),
    );
}

/// kit を閉じた後はトップレベルの候補に戻る。
/// Top-level candidates return after the kit is closed.
#[test]
fn top_level_after_kit() {
    assert_completion(
        &["kit k {\n  device d\n  bd { channel 10, note c2 }\n}\n‸"],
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
        &[
            "kit k {\n  ‸",
            "kit k {\n  de‸",
            // 楽器の `{ }` を閉じた後
            // After the `{ }` of an instrument is closed
            "kit k {\n  device d\n  bd { channel 10, note c2 }\n  ‸",
            "kit k {\n  device d\n  bd {\n    channel 10\n    note c2\n  }\n  ‸",
        ],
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

/// `stop ` の後は scene 名と session 名（clip 名は対象外）。
/// Scene and session names follow `stop `; clip names are not valid targets.
#[test]
fn stop_targets() {
    assert_completion(
        &["stop ‸", "stop my‸"],
        &[
            item(("my_scene", "scene"), Identifier),
            item(("my_session", "session"), Identifier),
        ],
    );
}

/// `mute ` / `unmute ` の後は clip 名。
/// Clip names follow `mute ` / `unmute `.
#[test]
fn mute_targets() {
    assert_completion(
        &["mute ‸", "unmute ‸", "mute my‸"],
        &[item(("my_clip", "clip"), Identifier)],
    );
}

/// `pause ` / `resume ` の後は scene 名、session 名、clip 名。
/// Scene, session, and clip names follow `pause ` / `resume `.
#[test]
fn pause_targets() {
    assert_completion(
        &["pause ‸", "resume ‸", "pause my‸"],
        &[
            item(("my_scene", "scene"), Identifier),
            item(("my_session", "session"), Identifier),
            item(("my_clip", "clip"), Identifier),
        ],
    );
}

/// 空白を書く前は、まだコマンド名の補完としてトップレベルの候補を出す。
/// Without a following space, the command name itself is still being completed.
#[test]
fn playback_commands_without_space() {
    assert_completion(
        &["stop‸", "pause‸", "resume‸", "mute‸", "unmute‸"],
        &top_level(),
    );
}

/// scene / session / clip が同じ名前でも、対象の候補には 1 度だけ出す。
/// A name shared by a scene, a session, and a clip is offered only once.
#[test]
fn shared_target_name_is_offered_once() {
    const SHARED: &str = "\
device d { port P }
instrument i { device d channel 1 }
clip same { i c:3:4 }
scene same { same }
session same { same }
";
    for marked in ["stop ‸", "pause ‸", "resume ‸"] {
        assert_eq!(
            complete_with(SHARED, marked),
            [item(("same", "scene"), Identifier)],
            "{marked:?}"
        );
    }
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

/// `arp(方向:` の後は 1 音の音価。
/// Step lengths follow `arp(direction:`.
#[test]
fn arpeggio_step() {
    let labels: Vec<String> = complete_with("", "clip c {\n  my_inst cm7 arp(up:‸")
        .into_iter()
        .map(|item| item.0)
        .collect();
    assert_eq!(labels, ["4", "8", "16", "32", "64"]);
}

/// clip の `[` の後はオプション。使用済みの bars / time / scale は除き、
/// 重ねて書ける `>>` / `<<` は常に出す。
/// Options follow `[` of a clip. Used bars / time / scale are excluded, while
/// `>>` / `<<`, which may be repeated, are always offered.
#[test]
fn clip_options() {
    assert_completion(
        &[
            "clip c [‸",
            "clip c [ba‸",
            "clip c [bars ‸",
            "clip c [>>] [‸",
            "clip c [>>] [<<] [‸",
            "clip c [foo 1] [‸",
        ],
        &keywords(&[BARS, TIME, SCALE, OCTAVE_UP, OCTAVE_DOWN]),
    );
    assert_completion(
        &["clip c [bars 4] [‸"],
        &keywords(&[TIME, SCALE, OCTAVE_UP, OCTAVE_DOWN]),
    );
    assert_completion(
        &["clip c [time 3/4] [‸"],
        &keywords(&[BARS, SCALE, OCTAVE_UP, OCTAVE_DOWN]),
    );
    assert_completion(
        &["clip c [scale c_minor] [‸"],
        &keywords(&[BARS, TIME, OCTAVE_UP, OCTAVE_DOWN]),
    );
    assert_completion(
        &["clip c [bars 4] [time 3/4] [scale c_minor] [‸"],
        &keywords(&[OCTAVE_UP, OCTAVE_DOWN]),
    );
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
