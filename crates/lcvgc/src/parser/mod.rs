/// セル列正規化モジュール (drum/CC/pitched で共通の `.` `|` `>N` 処理)
/// Cell-sequence normalization (shared `.`/`|`/`>N` handling).
pub mod cell_normalize;
/// クリップパーサーモジュール
/// Clip parser module
pub mod clip;
/// クリップ・アルペジオパーサーモジュール
/// Clip arpeggio parser module
pub mod clip_arpeggio;
/// クリップ・アーティキュレーションパーサーモジュール
/// Clip articulation parser module
pub mod clip_articulation;
/// クリップ・小節ジャンプパーサーモジュール
/// Clip bar jump parser module
pub mod clip_bar_jump;
/// クリップCCパーサーモジュール
/// Clip CC (Control Change) parser module
pub mod clip_cc;
/// クリップ・ドラムパーサーモジュール
/// Clip drum parser module
pub mod clip_drum;
/// クリップ・ノートパーサーモジュール
/// Clip note parser module
pub mod clip_note;
/// クリップオプションパーサーモジュール
/// Clip options parser module
pub mod clip_options;
/// クリップ・リピートパーサーモジュール
/// Clip repetition parser module
pub mod clip_repetition;
/// クリップ省略記法パーサーモジュール
/// Clip shorthand parser module
pub mod clip_shorthand;
/// 共通パーサーユーティリティモジュール
/// Common parser utility module
pub mod common;
/// デバイスパーサーモジュール
/// Device parser module
pub mod device;
/// インクルードパーサーモジュール
/// Include parser module
pub mod include;
/// インストゥルメントパーサーモジュール
/// Instrument parser module
pub mod instrument;
/// キットパーサーモジュール
/// Kit parser module
pub mod kit;
/// 再生コマンドパーサーモジュール
/// Playback command parser module
pub mod playback;
/// スケールパーサーモジュール
/// Scale parser module
pub mod scale;
/// シーンパーサーモジュール
/// Scene parser module
pub mod scene;
/// セッションパーサーモジュール
/// Session parser module
pub mod session;
/// テンポパーサーモジュール
/// Tempo parser module
pub mod tempo;
/// 変数パーサーモジュール
/// Variable parser module
pub mod var;

use nom::combinator::map;
use nom::IResult;

use crate::ast::{Block, TopLevelKeyword};
use common::ws;

/// 入力が指定したキーワードのブロックで始まるかを判定する。
///
/// `stop` / `pause` / `resume` は対象を省略できるので、直後の文字を問わない
/// （`stopfoo` も `stop` で始まるとみなす）。他は直後が半角空白 1 個のときだけ
/// 始まるとみなし、タブや改行は認めない。
///
/// Checks whether the input starts with a block of the given keyword.
///
/// `stop` / `pause` / `resume` may omit their target, so any following character
/// is accepted (`stopfoo` also counts as starting with `stop`). All others must
/// be followed by an ASCII space; a tab or newline does not count.
///
/// # Arguments
/// * `keyword` - 調べるキーワード / Keyword to look for
/// * `input` - 空白を読み飛ばした入力 / Input with leading whitespace skipped
fn starts_block(keyword: TopLevelKeyword, input: &str) -> bool {
    let Some(rest) = input.strip_prefix(keyword.keyword()) else {
        return false;
    };
    match keyword {
        TopLevelKeyword::Stop | TopLevelKeyword::Pause | TopLevelKeyword::Resume => true,
        TopLevelKeyword::Device
        | TopLevelKeyword::Instrument
        | TopLevelKeyword::Kit
        | TopLevelKeyword::Clip
        | TopLevelKeyword::Scene
        | TopLevelKeyword::Session
        | TopLevelKeyword::Tempo
        | TopLevelKeyword::Scale
        | TopLevelKeyword::Var
        | TopLevelKeyword::Include
        | TopLevelKeyword::Play
        | TopLevelKeyword::Mute
        | TopLevelKeyword::Unmute => rest.starts_with(' '),
    }
}

/// 先頭キーワードを見て、トップレベルブロックを1つパースする。
/// Parse a single top-level block by peeking at the first keyword.
///
/// # Errors
/// どのキーワードでも始まらなければ、空白を読み飛ばした位置の `nom::Err::Error`。
/// 始まる場合は、そのブロックのパーサのエラー
/// `nom::Err::Error` after the leading whitespace if no keyword matches;
/// otherwise the error of the parser for that block
pub fn parse_block(input: &str) -> IResult<&str, Block> {
    let (input, _) = ws(input)?;
    let Some(keyword) = TopLevelKeyword::ALL
        .into_iter()
        .find(|k| starts_block(*k, input))
    else {
        return Err(nom::Err::Error(nom::error::Error::new(
            input,
            nom::error::ErrorKind::Tag,
        )));
    };

    match keyword {
        TopLevelKeyword::Device => map(device::parse_device, Block::Device)(input),
        TopLevelKeyword::Instrument => map(instrument::parse_instrument, Block::Instrument)(input),
        TopLevelKeyword::Kit => map(kit::parse_kit, Block::Kit)(input),
        TopLevelKeyword::Clip => map(clip::parse_clip, Block::Clip)(input),
        TopLevelKeyword::Scene => map(scene::parse_scene, Block::Scene)(input),
        TopLevelKeyword::Session => map(session::parse_session, Block::Session)(input),
        TopLevelKeyword::Tempo => map(tempo::parse_tempo, Block::Tempo)(input),
        TopLevelKeyword::Scale => map(scale::parse_scale, Block::Scale)(input),
        TopLevelKeyword::Var => map(var::parse_var, Block::Var)(input),
        TopLevelKeyword::Include => map(include::parse_include, Block::Include)(input),
        TopLevelKeyword::Play => map(playback::parse_play, Block::Play)(input),
        TopLevelKeyword::Stop => map(playback::parse_stop, Block::Stop)(input),
        TopLevelKeyword::Pause => map(playback::parse_pause, Block::Pause)(input),
        TopLevelKeyword::Resume => map(playback::parse_resume, Block::Resume)(input),
        TopLevelKeyword::Mute => map(playback::parse_mute, Block::Mute)(input),
        TopLevelKeyword::Unmute => map(playback::parse_unmute, Block::Unmute)(input),
    }
}

/// ソースファイル全体をブロックのリストにパースする。
/// Parse an entire source file into a list of blocks.
pub fn parse_source(input: &str) -> IResult<&str, Vec<Block>> {
    let mut blocks = Vec::new();
    let mut remaining = input;

    loop {
        let (r, _) = ws(remaining)?;
        remaining = r;
        if remaining.is_empty() {
            break;
        }
        let (r, block) = parse_block(remaining)?;
        blocks.push(block);
        remaining = r;
    }

    Ok((remaining, blocks))
}

/// テスト用: 構文ドキュメントの例文が `parse_source` で最後まで解析できることを検証する
///
/// 各 `SyntaxDoc::example` について、解析が成功し、残りが空白だけで、
/// ブロックが 1 つ以上得られることを確かめる。各パーサのテストから自分の `DOCS` を渡して使う。
///
/// Test helper: asserts that every `SyntaxDoc::example` parses fully with
/// `parse_source` (success, only whitespace left, at least one block).
///
/// # Arguments
/// * `docs` - 検証する構文ドキュメント / docs to verify
///
/// # Panics
/// 解析に失敗した、読み残しがある、またはブロックが 1 つも無い場合、
/// その `id` を含むメッセージで panic する。
/// Panics with the doc `id` if parsing fails, input remains, or no block is found.
#[cfg(test)]
pub(crate) fn assert_docs_parse(docs: &[crate::ast::doc::SyntaxDoc]) {
    for doc in docs {
        match parse_source(doc.example) {
            Ok((rest, blocks)) => {
                assert!(
                    rest.trim().is_empty(),
                    "SyntaxDoc `{}`: example was not fully parsed; rest = {:?}",
                    doc.id,
                    rest
                );
                assert!(
                    !blocks.is_empty(),
                    "SyntaxDoc `{}`: example contains no block",
                    doc.id
                );
            }
            Err(e) => panic!("SyntaxDoc `{}`: example failed to parse: {:?}", doc.id, e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::*;

    // --- assert_docs_parse（構文ドキュメントの例文検証ヘルパ）のテスト ---

    /// テスト用の SyntaxDoc を作る / builds a SyntaxDoc for tests
    fn doc(id: &'static str, example: &'static str) -> crate::ast::doc::SyntaxDoc {
        crate::ast::doc::SyntaxDoc {
            id,
            title_ja: "t",
            title_en: "t",
            desc_ja: &[],
            desc_en: &[],
            example,
            render: crate::ast::doc::ExampleRender::Live,
            list: None,
        }
    }

    #[test]
    fn assert_docs_parse_accepts_complete_examples() {
        assert_docs_parse(&[
            doc("tempo", "tempo 120"),
            doc("multi", "// comment\ntempo 120\nscale c_minor\n"),
        ]);
    }

    #[test]
    fn assert_docs_parse_accepts_empty_docs() {
        assert_docs_parse(&[]);
    }

    #[test]
    #[should_panic(expected = "bad")]
    fn assert_docs_parse_rejects_unparsable_example() {
        assert_docs_parse(&[doc("bad", "tempo 120\nthis is not dsl")]);
    }

    #[test]
    #[should_panic(expected = "blank")]
    fn assert_docs_parse_rejects_example_without_blocks() {
        assert_docs_parse(&[doc("blank", "// only a comment\n")]);
    }

    /// 半角空白なしで始められるのは stop / pause / resume だけ
    /// Only stop / pause / resume may start a block without a following space
    #[test]
    fn only_stop_pause_resume_start_without_space() {
        for k in TopLevelKeyword::ALL {
            let word = k.keyword();
            assert!(starts_block(k, &format!("{word} x")), "{word}");
            let bare = matches!(
                k,
                TopLevelKeyword::Stop | TopLevelKeyword::Pause | TopLevelKeyword::Resume
            );
            for suffix in ["", "x", "\tx", "\nx"] {
                assert_eq!(
                    starts_block(k, &format!("{word}{suffix}")),
                    bare,
                    "{word}{suffix:?}"
                );
            }
            assert!(!starts_block(k, &format!("x{word} x")), "{word}");
        }
    }

    /// `ws` が読まない Unicode 空白が前にあると、その空白の位置で失敗する
    /// Leading Unicode whitespace not consumed by `ws` fails at that whitespace
    #[test]
    fn leading_unicode_space_fails_at_the_space() {
        for k in TopLevelKeyword::ALL {
            let input = format!("\u{3000}{} x", k.keyword());
            match parse_block(&input) {
                Err(nom::Err::Error(e)) => assert_eq!(e.input, input),
                other => panic!("{input}: {other:?}"),
            }
        }
    }

    #[test]
    fn test_parse_single_tempo() {
        let (rest, block) = parse_block("tempo 120").unwrap();
        assert_eq!(rest, "");
        assert!(matches!(
            block,
            Block::Tempo(crate::ast::tempo::Tempo::Absolute(120))
        ));
    }

    #[test]
    fn test_parse_multiple_blocks() {
        let input = r#"
tempo 120

device my_synth {
  port IAC Driver
}

clip bass_a [bars 1] {
  bass c:3:8 c eb f::4 g::2
}

scene intro {
  bass_a
}

play intro
"#;
        let (rest, blocks) = parse_source(input).unwrap();
        assert_eq!(rest, "");
        assert_eq!(blocks.len(), 5);
        assert!(matches!(blocks[0], Block::Tempo(_)));
        assert!(matches!(blocks[1], Block::Device(_)));
        assert!(matches!(blocks[2], Block::Clip(_)));
        assert!(matches!(blocks[3], Block::Scene(_)));
        assert!(matches!(blocks[4], Block::Play(_)));
    }

    #[test]
    fn test_parse_empty_source() {
        let (rest, blocks) = parse_source("").unwrap();
        assert_eq!(rest, "");
        assert!(blocks.is_empty());
    }

    #[test]
    fn test_parse_source_with_comments() {
        let input = r#"
// This is a comment
tempo 120
// Another comment
scale c_minor
"#;
        let (rest, blocks) = parse_source(input).unwrap();
        assert_eq!(rest, "");
        assert_eq!(blocks.len(), 2);
    }

    /// §10.4: pause / resume ブロックが parse_block でパースできる
    /// §10.4: parse_block dispatches pause / resume correctly
    #[test]
    fn test_parse_pause_resume_block() {
        let (_, b) = parse_block("pause").unwrap();
        assert!(matches!(b, Block::Pause(_)));

        let (_, b) = parse_block("pause verse").unwrap();
        if let Block::Pause(cmd) = b {
            assert_eq!(cmd.target, Some("verse".to_string()));
        } else {
            panic!("expected Block::Pause");
        }

        let (_, b) = parse_block("resume").unwrap();
        assert!(matches!(b, Block::Resume(_)));

        let (_, b) = parse_block("resume drums_a").unwrap();
        if let Block::Resume(cmd) = b {
            assert_eq!(cmd.target, Some("drums_a".to_string()));
        } else {
            panic!("expected Block::Resume");
        }
    }

    /// §10.4: pause/resume を含む複数ブロックの統合パース
    /// §10.4: integration parse with pause/resume among other blocks
    #[test]
    fn test_parse_source_with_pause_resume() {
        let input = r#"
tempo 120
play verse
pause
resume
pause drums_a
resume drums_a
stop
"#;
        let (rest, blocks) = parse_source(input).unwrap();
        assert_eq!(rest, "");
        assert_eq!(blocks.len(), 7);
        assert!(matches!(blocks[0], Block::Tempo(_)));
        assert!(matches!(blocks[1], Block::Play(_)));
        assert!(matches!(blocks[2], Block::Pause(_)));
        assert!(matches!(blocks[3], Block::Resume(_)));
        assert!(matches!(blocks[4], Block::Pause(_)));
        assert!(matches!(blocks[5], Block::Resume(_)));
        assert!(matches!(blocks[6], Block::Stop(_)));
    }

    /// §10.4: mute / unmute ブロックが parse_block でパースできる
    /// §10.4: parse_block dispatches mute / unmute correctly
    #[test]
    fn test_parse_mute_unmute_block() {
        let (_, b) = parse_block("mute drums_a").unwrap();
        if let Block::Mute(cmd) = b {
            assert_eq!(cmd.target, "drums_a".to_string());
        } else {
            panic!("expected Block::Mute");
        }

        let (_, b) = parse_block("unmute drums_a").unwrap();
        if let Block::Unmute(cmd) = b {
            assert_eq!(cmd.target, "drums_a".to_string());
        } else {
            panic!("expected Block::Unmute");
        }
    }

    /// §10.4: unmute は mute より先に判定される（`unmute` が `mute ` prefix に
    /// マッチしてしまわない）
    /// §10.4: parser dispatches `unmute` before `mute` so that the `unmute` prefix
    /// is not mistakenly handled as `mute`
    #[test]
    fn test_parse_unmute_before_mute() {
        let (_, b) = parse_block("unmute a").unwrap();
        assert!(matches!(b, Block::Unmute(_)));
    }
}
