use nom::{bytes::complete::tag, character::complete::char, IResult};

use crate::ast::doc::{ExampleRender, SyntaxDoc};
use crate::ast::playback::RepeatKeyword;
use crate::ast::session::*;
use crate::ast::TopLevelKeyword;
use crate::parser::common::{identifier, parse_u32, ws, ws1};

/// セッションエントリの修飾子をパースする: `[repeat N]` または `[loop]`
/// Parse a session entry modifier: `[repeat N]` or `[loop]`.
fn session_modifier(input: &str) -> IResult<&str, SessionRepeat> {
    let (input, _) = char('[')(input)?;
    let (input, _) = ws(input)?;

    // `repeat N`、`loop` の順に試す。`[repeatx 3]` の失敗位置を `repeat` の直後に
    // 保つため、語全体ではなく前方一致で見る
    // Try `repeat N` first, then `loop`. A prefix match, not a whole-word match,
    // keeps the failure position of `[repeatx 3]` right after `repeat`
    if let Ok((input, _)) =
        tag::<&str, &str, nom::error::Error<&str>>(RepeatKeyword::Repeat.keyword())(input)
    {
        let (input, _) = ws1(input)?;
        let (input, n) = parse_u32(input)?;
        let (input, _) = ws(input)?;
        let (input, _) = char(']')(input)?;
        Ok((input, SessionRepeat::Count(n)))
    } else {
        let (input, _) = tag(RepeatKeyword::Loop.keyword())(input)?;
        let (input, _) = ws(input)?;
        let (input, _) = char(']')(input)?;
        Ok((input, SessionRepeat::Loop))
    }
}

/// セッションエントリを1つパースする: シーン名とオプションの `[repeat N]` または `[loop]`
/// Parse a single session entry: `scene_name` with optional `[repeat N]` or `[loop]`.
fn session_entry(input: &str) -> IResult<&str, SessionEntry> {
    let (input, scene) = identifier(input)?;
    let (input, _) = ws(input)?;

    // Try to parse optional modifier
    let (input, repeat) = if input.starts_with('[') {
        let (input, modifier) = session_modifier(input)?;
        (input, modifier)
    } else {
        (input, SessionRepeat::Once)
    };

    Ok((
        input,
        SessionEntry {
            scene: scene.to_string(),
            repeat,
        },
    ))
}

/// セッション定義をパースする: `session NAME { entries... }`
/// Parse `session NAME { entries... }`.
pub fn parse_session(input: &str) -> IResult<&str, SessionDef> {
    let (input, _) = tag(TopLevelKeyword::Session.keyword())(input)?;
    let (input, _) = ws1(input)?;
    let (input, name) = identifier(input)?;
    let (input, _) = ws(input)?;
    let (input, _) = char('{')(input)?;

    let mut entries = Vec::new();
    let mut input = input;

    loop {
        let (rest, _) = ws(input)?;
        input = rest;

        if input.starts_with('}') {
            let (rest, _) = char('}')(input)?;
            input = rest;
            break;
        }

        let (rest, entry) = session_entry(input)?;
        entries.push(entry);
        input = rest;
    }

    Ok((
        input,
        SessionDef {
            name: name.to_string(),
            entries,
        },
    ))
}

/// この構文の説明と例文（文法チュートリアルの素材。`lsp::tutorial` が集める）
/// Syntax docs for this parser (tutorial material collected by `lsp::tutorial`).
pub const DOCS: &[SyntaxDoc] = &[SyntaxDoc {
    id: "session",
    title_ja: "セッション（曲の構成）",
    title_en: "Session (song structure)",
    desc_ja: &[
        "scene を再生する順番を並べて、曲全体の構成を書く。",
        "記法: session <名前> { <scene名> [repeat N] ... }",
        "[repeat N] で N 回繰り返す。省略すると 1 回。",
        "[loop] を付けると、その scene で止まって繰り返し続ける。",
    ],
    desc_en: &[
        "Lists scenes in playback order to describe the whole song.",
        "Syntax: session <name> { <scene> [repeat N] ... }",
        "[repeat N] repeats N times; without it, the scene plays once.",
        "[loop] stays on that scene and keeps repeating it.",
    ],
    example: "session my_song {\n\tintro [repeat 2]\n\tverse [repeat 4]\n\tbuildup [loop]\n}",
    render: ExampleRender::Live,
    list: None,
}];

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn test_simple_session_one_scene() {
        let (rest, session) = parse_session("session live { intro }").unwrap();
        assert_eq!(rest, "");
        assert_eq!(session.name, "live");
        assert_eq!(session.entries.len(), 1);
        assert_eq!(session.entries[0].scene, "intro");
        assert_eq!(session.entries[0].repeat, SessionRepeat::Once);
    }

    #[test]
    fn test_session_with_repeat() {
        let (rest, session) = parse_session("session live { verse [repeat 4] }").unwrap();
        assert_eq!(rest, "");
        assert_eq!(session.entries.len(), 1);
        assert_eq!(session.entries[0].scene, "verse");
        assert_eq!(session.entries[0].repeat, SessionRepeat::Count(4));
    }

    #[test]
    fn test_session_with_loop() {
        let (rest, session) = parse_session("session live { ambient [loop] }").unwrap();
        assert_eq!(rest, "");
        assert_eq!(session.entries.len(), 1);
        assert_eq!(session.entries[0].scene, "ambient");
        assert_eq!(session.entries[0].repeat, SessionRepeat::Loop);
    }

    #[test]
    fn test_session_mixed_entries() {
        let input = "session main {
            intro
            verse [repeat 4]
            chorus [repeat 2]
            bridge
            outro [loop]
        }";
        let (rest, session) = parse_session(input).unwrap();
        assert_eq!(rest, "");
        assert_eq!(session.name, "main");
        assert_eq!(session.entries.len(), 5);
        assert_eq!(session.entries[0].scene, "intro");
        assert_eq!(session.entries[0].repeat, SessionRepeat::Once);
        assert_eq!(session.entries[1].scene, "verse");
        assert_eq!(session.entries[1].repeat, SessionRepeat::Count(4));
        assert_eq!(session.entries[2].scene, "chorus");
        assert_eq!(session.entries[2].repeat, SessionRepeat::Count(2));
        assert_eq!(session.entries[3].scene, "bridge");
        assert_eq!(session.entries[3].repeat, SessionRepeat::Once);
        assert_eq!(session.entries[4].scene, "outro");
        assert_eq!(session.entries[4].repeat, SessionRepeat::Loop);
    }

    #[test]
    fn test_session_multiple_entries() {
        let input = "session set { intro verse chorus }";
        let (rest, session) = parse_session(input).unwrap();
        assert_eq!(rest, "");
        assert_eq!(session.entries.len(), 3);
        assert_eq!(session.entries[0].scene, "intro");
        assert_eq!(session.entries[1].scene, "verse");
        assert_eq!(session.entries[2].scene, "chorus");
        // All default to Once
        for entry in &session.entries {
            assert_eq!(entry.repeat, SessionRepeat::Once);
        }
    }

    /// 構文ドキュメントの例文がパーサで最後まで解析できる
    /// Every syntax-doc example parses fully.
    #[test]
    fn docs_examples_parse() {
        assert!(!DOCS.is_empty());
        crate::parser::assert_docs_parse(DOCS);
    }
}
