use nom::{
    bytes::complete::tag,
    character::complete::{char, space0, space1},
    combinator::opt,
    sequence::{delimited, preceded, tuple},
    IResult,
};

use crate::ast::doc::{ExampleRender, SyntaxDoc};
use crate::ast::playback::*;
use crate::ast::TopLevelKeyword;
use crate::parser::common::{identifier, keyword, parse_u32};

/// リピート指定の中身をパースする: `repeat N` または `loop`
/// Parse the contents of a repeat spec: `repeat N` or `loop`
fn parse_repeat_spec(input: &str) -> IResult<&str, RepeatSpec> {
    let (input, kind) = keyword::<RepeatKeyword>(input)?;
    match kind {
        RepeatKeyword::Repeat => {
            let (input, _) = space1(input)?;
            let (input, n) = parse_u32(input)?;
            Ok((input, RepeatSpec::Count(n)))
        }
        RepeatKeyword::Loop => Ok((input, RepeatSpec::Loop)),
    }
}

/// ブラケット内のリピート指定をパースする: `[repeat N]` または `[loop]`
/// Parse repeat spec inside brackets: `[repeat N]` or `[loop]`
fn parse_bracket_repeat(input: &str) -> IResult<&str, RepeatSpec> {
    delimited(tuple((space0, char('['))), parse_repeat_spec, char(']'))(input)
}

/// 再生コマンドをパースする: `play NAME`, `play NAME [repeat N]`, `play NAME [loop]`,
/// `play session NAME`, `play session NAME [...]`
/// Parse: `play NAME`, `play NAME [repeat N]`, `play NAME [loop]`,
///        `play session NAME`, `play session NAME [...]`
pub fn parse_play(input: &str) -> IResult<&str, PlayCommand> {
    let (input, _) = tag(TopLevelKeyword::Play.keyword())(input)?;
    let (input, _) = space1(input)?;

    // 語全体が `session` のときだけ session の指定とみなし、後に続く名前を必須とする。
    // `session_a` のように `session` で始まるだけの語は scene 名になる
    // Only the whole word `session` selects a session, and a name must follow.
    // A word that merely starts with `session`, such as `session_a`, is a scene name
    let (input, target) = match keyword::<PlayTargetKeyword>(input) {
        Ok((rest, PlayTargetKeyword::Session)) => {
            let (rest, name) = preceded(space1, identifier)(rest)?;
            (rest, PlayTarget::Session(name.to_string()))
        }
        Err(_) => {
            let (rest, name) = identifier(input)?;
            (rest, PlayTarget::Scene(name.to_string()))
        }
    };

    let (input, repeat) = match opt(parse_bracket_repeat)(input)? {
        (rest, Some(r)) => (rest, r),
        (rest, None) => (rest, RepeatSpec::Once),
    };

    Ok((input, PlayCommand { target, repeat }))
}

/// 停止コマンドをパースする: `stop` または `stop NAME`
/// Parse: `stop` or `stop NAME`
pub fn parse_stop(input: &str) -> IResult<&str, StopCommand> {
    let (input, _) = tag(TopLevelKeyword::Stop.keyword())(input)?;
    let (input, target) = opt(preceded(space1, identifier))(input)?;
    Ok((
        input,
        StopCommand {
            target: target.map(|s| s.to_string()),
        },
    ))
}

/// ポーズコマンドをパースする: `pause` または `pause NAME`（§10.4）
///
/// `NAME` は scene/session/clip のいずれかを指す識別子。
/// 名前付き場合の対象解決（scene/session/clip 判別、名前不一致時の no-op 扱い）は
/// Evaluator 側で行う。
///
/// Parse: `pause` or `pause NAME` (§10.4).
/// `NAME` is an identifier referring to a scene, session, or clip. Target
/// resolution and no-op handling on name mismatch are performed by the
/// evaluator.
pub fn parse_pause(input: &str) -> IResult<&str, PauseCommand> {
    let (input, _) = tag(TopLevelKeyword::Pause.keyword())(input)?;
    let (input, target) = opt(preceded(space1, identifier))(input)?;
    Ok((
        input,
        PauseCommand {
            target: target.map(|s| s.to_string()),
        },
    ))
}

/// 再開コマンドをパースする: `resume` または `resume NAME`（§10.4）
///
/// `NAME` は Paused 中の scene/session 名、または clip 名。
/// 名前不一致時の no-op 扱いは Evaluator 側で行う。
///
/// Parse: `resume` or `resume NAME` (§10.4).
/// `NAME` is a paused scene/session name or a clip name. No-op handling on
/// name mismatch is performed by the evaluator.
pub fn parse_resume(input: &str) -> IResult<&str, ResumeCommand> {
    let (input, _) = tag(TopLevelKeyword::Resume.keyword())(input)?;
    let (input, target) = opt(preceded(space1, identifier))(input)?;
    Ok((
        input,
        ResumeCommand {
            target: target.map(|s| s.to_string()),
        },
    ))
}

/// クリップ・ミュートコマンドをパースする: `mute NAME`（§10.4）
///
/// `NAME` は `active_scene` 内の clip 名。名前不一致時の no-op 扱いは
/// Evaluator 側で行う。`stop <clip>` のリネーム先として追加された構文で、
/// 引数なしの `mute` は受理しない（scene/session 全体は `stop` が扱う）。
///
/// Parse: `mute NAME` (§10.4). `NAME` is a clip inside `active_scene`.
/// No-op handling on name mismatch happens in the evaluator. A bare `mute`
/// is rejected because scene/session-wide control belongs to `stop`.
pub fn parse_mute(input: &str) -> IResult<&str, MuteCommand> {
    let (input, _) = tag(TopLevelKeyword::Mute.keyword())(input)?;
    let (input, _) = space1(input)?;
    let (input, name) = identifier(input)?;
    Ok((
        input,
        MuteCommand {
            target: name.to_string(),
        },
    ))
}

/// クリップ・アンミュートコマンドをパースする: `unmute NAME`（§10.4）
///
/// `NAME` は `active_scene` 内の clip 名。名前不一致時の no-op 扱いは
/// Evaluator 側で行う。引数なしの `unmute` は受理しない。
///
/// Parse: `unmute NAME` (§10.4). `NAME` is a clip inside `active_scene`.
/// No-op handling on name mismatch happens in the evaluator. A bare `unmute`
/// is rejected.
pub fn parse_unmute(input: &str) -> IResult<&str, UnmuteCommand> {
    let (input, _) = tag(TopLevelKeyword::Unmute.keyword())(input)?;
    let (input, _) = space1(input)?;
    let (input, name) = identifier(input)?;
    Ok((
        input,
        UnmuteCommand {
            target: name.to_string(),
        },
    ))
}

/// この構文の説明と例文（文法チュートリアルの素材。`lsp::tutorial` が集める）
/// Syntax docs for this parser (tutorial material collected by `lsp::tutorial`).
pub const DOCS: &[SyntaxDoc] = &[
    SyntaxDoc {
        id: "playback.play",
        title_ja: "シーン再生 (play)",
        title_en: "Playing a scene (play)",
        desc_ja: &[
            "play シーン名 で 1 回再生して止まる。",
            "[repeat N] で N 回繰り返し、[loop] で次の play まで無限ループ。",
        ],
        desc_en: &[
            "play SCENE plays the scene once and stops.",
            "[repeat N] repeats N times; [loop] loops until the next play.",
        ],
        example: "play verse\nplay verse [repeat 4]\nplay verse [loop]",
        render: ExampleRender::Commented,
        list: None,
    },
    SyntaxDoc {
        id: "playback.play_session",
        title_ja: "セッション再生 (play session)",
        title_en: "Playing a session (play session)",
        desc_ja: &[
            "play session セッション名 でセッションを先頭から再生する。",
            "[repeat N] / [loop] でセッション全体を繰り返す。",
        ],
        desc_en: &[
            "play session NAME plays the session from the beginning.",
            "[repeat N] / [loop] repeats the whole session.",
        ],
        example:
            "play session my_song\nplay session my_song [repeat 2]\nplay session my_song [loop]",
        render: ExampleRender::Commented,
        list: None,
    },
    SyntaxDoc {
        id: "playback.stop",
        title_ja: "停止 (stop)",
        title_en: "Stopping (stop)",
        desc_ja: &[
            "stop で全体を停止する（位相はリセットされ、次の play は頭から）。",
            "stop 名前 は再生中の scene / session 名と一致したときだけ停止する。",
            "一致しなければ何もしない（no-op）。",
        ],
        desc_en: &[
            "stop stops everything (the phase is reset; the next play starts over).",
            "stop NAME stops only if the playing scene / session has that name.",
            "Otherwise it does nothing (no-op).",
        ],
        example: "stop\nstop verse\nstop my_song",
        render: ExampleRender::Commented,
        list: None,
    },
    SyntaxDoc {
        id: "playback.pause_resume",
        title_ja: "一時停止と再開 (pause / resume)",
        title_en: "Pause and resume (pause / resume)",
        desc_ja: &[
            "pause で時間を凍結し、resume でその位置から再開する。",
            "scene / session 名を付けると、再生中の名前と一致したときだけ全体を操作する。",
            "clip 名を付けると、その clip だけを凍結・再開する。",
        ],
        desc_en: &[
            "pause freezes time; resume continues from that point.",
            "With a scene / session name, it acts only if that one is playing.",
            "With a clip name, only that clip is frozen / resumed.",
        ],
        example: "pause\nresume\npause verse\nresume verse\npause drums_a\nresume drums_a",
        render: ExampleRender::Commented,
        list: None,
    },
    SyntaxDoc {
        id: "playback.mute",
        title_ja: "クリップのミュート (mute / unmute)",
        title_en: "Muting a clip (mute / unmute)",
        desc_ja: &[
            "mute clip名 で時間を進めたまま音だけ止める（位相は維持）。",
            "unmute clip名 で拍を合わせたまま即座に鳴り始める。",
            "clip 名は必須。scene / session 全体には stop / pause を使う。",
        ],
        desc_en: &[
            "mute CLIP silences a clip while time keeps going (phase is kept).",
            "unmute CLIP brings it back in right away, still on the beat.",
            "A clip name is required; use stop / pause for a whole scene / session.",
        ],
        example: "mute drums_a\nunmute drums_a",
        render: ExampleRender::Commented,
        list: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// 構文ドキュメントの例文がパーサで最後まで解析できる
    /// Every syntax-doc example parses fully.
    #[test]
    fn docs_examples_parse() {
        assert!(!DOCS.is_empty());
        crate::parser::assert_docs_parse(DOCS);
    }

    // --- play scene tests ---

    #[test]
    fn play_scene_once() {
        let (rest, cmd) = parse_play("play verse").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, PlayTarget::Scene("verse".into()));
        assert_eq!(cmd.repeat, RepeatSpec::Once);
    }

    #[test]
    fn play_scene_repeat() {
        let (rest, cmd) = parse_play("play chorus [repeat 8]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, PlayTarget::Scene("chorus".into()));
        assert_eq!(cmd.repeat, RepeatSpec::Count(8));
    }

    #[test]
    fn play_scene_loop() {
        let (rest, cmd) = parse_play("play verse [loop]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, PlayTarget::Scene("verse".into()));
        assert_eq!(cmd.repeat, RepeatSpec::Loop);
    }

    // --- play session tests ---

    #[test]
    fn play_session_once() {
        let (rest, cmd) = parse_play("play session main").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, PlayTarget::Session("main".into()));
        assert_eq!(cmd.repeat, RepeatSpec::Once);
    }

    #[test]
    fn play_session_loop() {
        let (rest, cmd) = parse_play("play session main [loop]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, PlayTarget::Session("main".into()));
        assert_eq!(cmd.repeat, RepeatSpec::Loop);
    }

    #[test]
    fn play_session_repeat() {
        let (rest, cmd) = parse_play("play session main [repeat 3]").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, PlayTarget::Session("main".into()));
        assert_eq!(cmd.repeat, RepeatSpec::Count(3));
    }

    /// `session` で始まるだけの名前は scene 名として読む（#119）
    /// A name merely starting with `session` is read as a scene name (#119)
    #[test]
    fn play_scene_named_with_session_prefix() {
        for (input, name, repeat) in [
            ("play session_a", "session_a", RepeatSpec::Once),
            ("play sessions", "sessions", RepeatSpec::Once),
            ("play session_a [loop]", "session_a", RepeatSpec::Loop),
        ] {
            let (rest, cmd) = parse_play(input).unwrap();
            assert_eq!(rest, "", "{input}");
            assert_eq!(cmd.target, PlayTarget::Scene(name.into()), "{input}");
            assert_eq!(cmd.repeat, repeat, "{input}");
        }
    }

    /// `play session` の後の名前は省略できない
    /// The name after `play session` cannot be omitted
    #[test]
    fn play_session_requires_name() {
        for input in ["play session", "play session ", "play session [loop]"] {
            assert!(parse_play(input).is_err(), "{input}");
        }
    }

    // --- stop tests ---

    #[test]
    fn stop_all() {
        let (rest, cmd) = parse_stop("stop").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, None);
    }

    #[test]
    fn stop_specific() {
        let (rest, cmd) = parse_stop("stop drums_a").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, Some("drums_a".into()));
    }

    // --- pause tests (§10.4) ---

    /// 引数なしの pause は全体 pause
    /// Bare `pause` targets the whole playback
    #[test]
    fn pause_all() {
        let (rest, cmd) = parse_pause("pause").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, None);
    }

    /// 名前付き pause
    /// Pause with a target name
    #[test]
    fn pause_named() {
        let (rest, cmd) = parse_pause("pause drums_a").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, Some("drums_a".into()));
    }

    /// scene 名を target として pause
    /// Pause with a scene name as target
    #[test]
    fn pause_scene_name() {
        let (rest, cmd) = parse_pause("pause verse").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, Some("verse".into()));
    }

    // --- resume tests (§10.4) ---

    /// 引数なしの resume は全体 resume
    /// Bare `resume` targets the whole playback
    #[test]
    fn resume_all() {
        let (rest, cmd) = parse_resume("resume").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, None);
    }

    /// 名前付き resume
    /// Resume with a target name
    #[test]
    fn resume_named() {
        let (rest, cmd) = parse_resume("resume drums_a").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, Some("drums_a".into()));
    }

    /// session 名を target として resume
    /// Resume with a session name as target
    #[test]
    fn resume_session_name() {
        let (rest, cmd) = parse_resume("resume main").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, Some("main".into()));
    }

    // --- mute / unmute tests (§10.4) ---

    /// `mute <clip>` はパースに成功し target が格納される
    /// `mute <clip>` parses successfully with target populated
    #[test]
    fn mute_with_target() {
        let (rest, cmd) = parse_mute("mute drums_a").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, "drums_a");
    }

    /// 引数なしの `mute` はエラーになる（clip 名必須）
    /// Bare `mute` fails because the clip name is required
    #[test]
    fn mute_without_target_fails() {
        assert!(parse_mute("mute").is_err());
    }

    /// `unmute <clip>` はパースに成功し target が格納される
    /// `unmute <clip>` parses successfully with target populated
    #[test]
    fn unmute_with_target() {
        let (rest, cmd) = parse_unmute("unmute drums_a").unwrap();
        assert_eq!(rest, "");
        assert_eq!(cmd.target, "drums_a");
    }

    /// 引数なしの `unmute` はエラーになる（clip 名必須）
    /// Bare `unmute` fails because the clip name is required
    #[test]
    fn unmute_without_target_fails() {
        assert!(parse_unmute("unmute").is_err());
    }
}
