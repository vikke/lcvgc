//! DSL キーワードの受理・拒否を固定するテスト。
//!
//! キーワードの綴りを `ast` の enum に一元化しても、受理する入力・拒否する入力・
//! 失敗位置・読み残しが変わらないことを確かめる。期待値は一元化前の実装で得た実際の
//! 結果であり、`stopfoo` のように望ましいとは言えない挙動も含めてそのまま記録する。
//! ただし、`play session_a`（#119）のように後から意図して変えた挙動は、変更後の結果を記録する。
//! `nom` の `ErrorKind` は本番コードが見ていないため固定しない。
//!
//! Tests pinning which DSL inputs are accepted or rejected.
//!
//! They ensure that moving the keyword spellings into the `ast` enums does not
//! change accepted inputs, rejected inputs, failure positions, or the remaining
//! input. Expected values are the actual results of the implementation before
//! that move, including questionable ones such as `stopfoo`. Behavior changed on
//! purpose since then, such as `play session_a` (#119), is recorded as changed.
//! The `ErrorKind` of `nom` is not pinned because no production code looks at it.

use lcvgc::ast::clip::{ClipBody, ClipDef, PitchedElement};
use lcvgc::ast::clip_note::NoteEvent;
use lcvgc::ast::Block;
use lcvgc::lsp::span_parser::span_parse_source;
use lcvgc::parser::{common::ws, parse_block, parse_source};

/// 失敗位置として記録する文字数。
/// Number of characters recorded as the failure position.
const POSITION_CHARS: usize = 20;

/// 1 件の入力と、`parse_block` を繰り返したときに得られる結果の列。
/// One input and the trace obtained by applying `parse_block` repeatedly.
type Case = (&'static str, &'static [&'static str]);

/// clip の要点（オプション、本体の種類、行、アルペジオ）を 1 行の文字列にする。
/// Summarizes a clip (options, body kind, rows, arpeggios) in one line.
fn describe_clip(clip: &ClipDef) -> String {
    let o = &clip.options;
    let options = format!(
        "bars={:?} time={:?} scale={:?} shift={}",
        o.bars,
        o.time_sig,
        o.scale.as_ref().map(|s| (s.root, s.scale_type)),
        o.octave_shift
    );
    let body = match &clip.body {
        ClipBody::Drum(d) => {
            let rows: Vec<&str> = d.rows.iter().map(|r| r.instrument.as_str()).collect();
            format!("drum kit={} res={} rows={rows:?}", d.kit, d.resolution)
        }
        ClipBody::Pitched(p) => {
            let lines: Vec<String> = p
                .lines
                .iter()
                .map(|l| {
                    let arps: Vec<_> = l
                        .elements
                        .iter()
                        .filter_map(|e| match e {
                            PitchedElement::ChordBracket { arpeggio, .. }
                            | PitchedElement::Note(NoteEvent::ChordName { arpeggio, .. }, _, _) => {
                                arpeggio.map(|a| (a.direction, a.step, a.step_dotted))
                            }
                            _ => None,
                        })
                        .collect();
                    format!("{}:{} arps={arps:?}", l.instrument, l.elements.len())
                })
                .collect();
            format!("pitched lines={lines:?}")
        }
    };
    format!("Clip {} {options} {body}", clip.name)
}

/// ブロックの内容を 1 行の文字列にする。
/// Renders the contents of a block in one line.
fn describe_block(block: &Block) -> String {
    match block {
        Block::Clip(c) => describe_clip(c),
        Block::Instrument(i) => {
            let vars: Vec<String> = i
                .local_vars
                .iter()
                .map(|v| format!("{}={}", v.name, v.value))
                .collect();
            let ccs: Vec<_> = i
                .cc_mappings
                .iter()
                .map(|c| (&c.alias, c.cc_number, &c.cc_number_ref))
                .collect();
            format!(
                "Instrument {} device={} ch={} note={:?} gate={:?}/{:?} vel={:?}/{:?}/{:?} cc={ccs:?} vars={vars:?} refs={:?}",
                i.name,
                i.device,
                i.channel.as_one_based(),
                i.note.as_ref().map(|n| (n.name, n.octave)),
                i.gate_normal,
                i.gate_staccato,
                i.velocity_normal,
                i.velocity_accent,
                i.velocity_ghost,
                [
                    &i.unresolved.channel,
                    &i.unresolved.gate_normal,
                    &i.unresolved.gate_staccato,
                    &i.unresolved.velocity_normal,
                    &i.unresolved.velocity_accent,
                    &i.unresolved.velocity_ghost,
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
            )
        }
        Block::Kit(k) => {
            let instruments: Vec<String> = k
                .instruments
                .iter()
                .map(|i| {
                    format!(
                        "{} ch={} note={:?}{} gate={:?}/{:?} vel={:?}/{:?}/{:?}",
                        i.name,
                        i.channel.as_one_based(),
                        i.note.name,
                        i.note.octave,
                        i.gate_normal,
                        i.gate_staccato,
                        i.velocity_normal,
                        i.velocity_accent,
                        i.velocity_ghost
                    )
                })
                .collect();
            format!("Kit {} device={} {instruments:?}", k.name, k.device)
        }
        other => format!("{other:?}"),
    }
}

/// `parse_block` を入力の終わりか失敗まで繰り返し、各回の結果を文字列の列にする。
///
/// 成功は `Ok <内容> rest=<読み残し>`、失敗は `Error @<失敗位置>` または
/// `Failure @<失敗位置>` と表す。`parse_source` の結果と食い違わないことも確かめる。
///
/// Applies `parse_block` until the end of input or a failure and renders each
/// result: `Ok <contents> rest=<remaining>`, or `Error @<position>` /
/// `Failure @<position>`. Also asserts agreement with `parse_source`.
///
/// # Arguments
/// * `input` - DSL ソース / DSL source
///
/// # Returns
/// 各ブロックの結果 / The result of each block
fn trace(input: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut blocks = Vec::new();
    let mut rest = input;
    loop {
        rest = ws(rest).expect("ws never fails").0;
        if rest.is_empty() {
            assert_eq!(parse_source(input), Ok(("", blocks)), "{input:?}");
            return lines;
        }
        match parse_block(rest) {
            Ok((r, block)) => {
                lines.push(format!("Ok {} rest={r:?}", describe_block(&block)));
                blocks.push(block);
                rest = r;
            }
            Err(err) => {
                assert_eq!(parse_source(input).as_ref(), Err(&err), "{input:?}");
                let (kind, e) = match err {
                    nom::Err::Error(e) => ("Error", e),
                    nom::Err::Failure(e) => ("Failure", e),
                    nom::Err::Incomplete(_) => unreachable!("complete parsers only"),
                };
                let position: String = e.input.chars().take(POSITION_CHARS).collect();
                lines.push(format!("{kind} @{position:?}"));
                return lines;
            }
        }
    }
}

/// `span_parse_source` のブロック数とエラー（範囲とメッセージ）を文字列の列にする。
/// Renders the block count and the errors (span and message) of `span_parse_source`.
fn diagnostics(input: &str) -> Vec<String> {
    let outcome = span_parse_source(input);
    let mut lines = vec![format!("blocks={}", outcome.blocks.len())];
    lines.extend(
        outcome
            .errors
            .iter()
            .map(|e| format!("{}..{} {}", e.span.start, e.span.end, e.message)),
    );
    lines
}

/// 全件を評価し、期待値と異なるものをまとめて報告する。
/// Evaluates every case and reports all mismatches at once.
///
/// # Panics
/// 1 件でも期待値と異なる場合 / If any case differs from its expectation
fn assert_cases(cases: &[Case], eval: fn(&str) -> Vec<String>) {
    let mismatches: Vec<String> = cases
        .iter()
        .filter_map(|(input, expected)| {
            let actual = eval(input);
            (actual != *expected)
                .then(|| format!("{input:?}\n  expected: {expected:#?}\n  actual: {actual:#?}"))
        })
        .collect();
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

/// stop / pause / resume は直後の空白を要求せず、mute / unmute / play は半角空白を要求する。
/// stop / pause / resume need no following space; mute / unmute / play need one.
#[test]
fn toplevel_command_boundaries() {
    const CASES: &[Case] = &[
        (
            "stop",
            &[r#"Ok Stop(StopCommand { target: None }) rest="""#],
        ),
        (
            "stop\n",
            &[r#"Ok Stop(StopCommand { target: None }) rest="\n""#],
        ),
        (
            "stop verse",
            &[r#"Ok Stop(StopCommand { target: Some("verse") }) rest="""#],
        ),
        (
            "stop\tverse",
            &[r#"Ok Stop(StopCommand { target: Some("verse") }) rest="""#],
        ),
        (
            "stop\nverse",
            &[
                r#"Ok Stop(StopCommand { target: None }) rest="\nverse""#,
                r#"Error @"verse""#,
            ],
        ),
        (
            "stopfoo",
            &[
                r#"Ok Stop(StopCommand { target: None }) rest="foo""#,
                r#"Error @"foo""#,
            ],
        ),
        (
            "stop_all",
            &[
                r#"Ok Stop(StopCommand { target: None }) rest="_all""#,
                r#"Error @"_all""#,
            ],
        ),
        (
            "stopplay verse",
            &[
                r#"Ok Stop(StopCommand { target: None }) rest="play verse""#,
                r#"Ok Play(PlayCommand { target: Scene("verse"), repeat: Once }) rest="""#,
            ],
        ),
        (
            "stop stop",
            &[r#"Ok Stop(StopCommand { target: Some("stop") }) rest="""#],
        ),
        (
            "stop play",
            &[r#"Ok Stop(StopCommand { target: Some("play") }) rest="""#],
        ),
        (
            "pause",
            &[r#"Ok Pause(PauseCommand { target: None }) rest="""#],
        ),
        (
            "pause verse",
            &[r#"Ok Pause(PauseCommand { target: Some("verse") }) rest="""#],
        ),
        (
            "pausex",
            &[
                r#"Ok Pause(PauseCommand { target: None }) rest="x""#,
                r#"Error @"x""#,
            ],
        ),
        (
            "pause\tverse",
            &[r#"Ok Pause(PauseCommand { target: Some("verse") }) rest="""#],
        ),
        (
            "resume",
            &[r#"Ok Resume(ResumeCommand { target: None }) rest="""#],
        ),
        (
            "resume verse",
            &[r#"Ok Resume(ResumeCommand { target: Some("verse") }) rest="""#],
        ),
        (
            "resumex",
            &[
                r#"Ok Resume(ResumeCommand { target: None }) rest="x""#,
                r#"Error @"x""#,
            ],
        ),
        (
            "resume\tverse",
            &[r#"Ok Resume(ResumeCommand { target: Some("verse") }) rest="""#],
        ),
        (
            "mute drums",
            &[r#"Ok Mute(MuteCommand { target: "drums" }) rest="""#],
        ),
        ("mute", &[r#"Error @"mute""#]),
        ("mute\tdrums", &[r#"Error @"mute\tdrums""#]),
        ("mute\ndrums", &[r#"Error @"mute\ndrums""#]),
        (
            "mute  drums",
            &[r#"Ok Mute(MuteCommand { target: "drums" }) rest="""#],
        ),
        ("mutex", &[r#"Error @"mutex""#]),
        ("mute 1", &[r#"Error @"1""#]),
        (
            "unmute drums",
            &[r#"Ok Unmute(UnmuteCommand { target: "drums" }) rest="""#],
        ),
        ("unmute", &[r#"Error @"unmute""#]),
        ("unmute\tdrums", &[r#"Error @"unmute\tdrums""#]),
        ("unmutex", &[r#"Error @"unmutex""#]),
        (
            "mute mute",
            &[r#"Ok Mute(MuteCommand { target: "mute" }) rest="""#],
        ),
    ];
    assert_cases(CASES, trace);
}

/// ブロックのキーワードは直後が半角空白のときだけ認識する。
/// Block keywords are recognized only when a space follows directly.
#[test]
fn toplevel_block_boundaries() {
    const CASES: &[Case] = &[
        (
            "device foo { port P }",
            &[r#"Ok Device(DeviceDef { name: "foo", port: "P", transport: true }) rest="""#],
        ),
        (
            "device\tfoo { port P }",
            &[r#"Error @"device\tfoo { port P ""#],
        ),
        (
            "device\nfoo { port P }",
            &[r#"Error @"device\nfoo { port P ""#],
        ),
        (
            "device/**/foo { port P }",
            &[r#"Error @"device/**/foo { port""#],
        ),
        (
            "device /* c */ foo { port P }",
            &[r#"Ok Device(DeviceDef { name: "foo", port: "P", transport: true }) rest="""#],
        ),
        (
            "devicefoo { port P }",
            &[r#"Error @"devicefoo { port P }""#],
        ),
        ("deviceX", &[r#"Error @"deviceX""#]),
        ("device", &[r#"Error @"device""#]),
        (
            "instrument\ti { device d channel 1 }",
            &[r#"Error @"instrument\ti { devic""#],
        ),
        ("instruments i {}", &[r#"Error @"instruments i {}""#]),
        ("kit\tk {}", &[r#"Error @"kit\tk {}""#]),
        ("kits k {}", &[r#"Error @"kits k {}""#]),
        ("clip\tc {}", &[r#"Error @"clip\tc {}""#]),
        ("clips c {}", &[r#"Error @"clips c {}""#]),
        ("scene\ts {}", &[r#"Error @"scene\ts {}""#]),
        ("scenes s {}", &[r#"Error @"scenes s {}""#]),
        (
            "scene s {}",
            &[r#"Ok Scene(SceneDef { name: "s", entries: [] }) rest="""#],
        ),
        (
            "scene s{}",
            &[r#"Ok Scene(SceneDef { name: "s", entries: [] }) rest="""#],
        ),
        ("session\ts {}", &[r#"Error @"session\ts {}""#]),
        ("sessions s {}", &[r#"Error @"sessions s {}""#]),
        (
            "session s {}",
            &[r#"Ok Session(SessionDef { name: "s", entries: [] }) rest="""#],
        ),
        ("tempo 120", &[r#"Ok Tempo(Absolute(120)) rest="""#]),
        ("tempo +5", &[r#"Ok Tempo(Relative(5)) rest="""#]),
        ("tempo\t120", &[r#"Error @"tempo\t120""#]),
        ("tempo120", &[r#"Error @"tempo120""#]),
        ("tempo x", &[r#"Error @"x""#]),
        ("tempo  120", &[r#"Ok Tempo(Absolute(120)) rest="""#]),
        (
            "scale c_minor",
            &[r#"Ok Scale(ScaleDef { root: C, scale_type: Minor }) rest="""#],
        ),
        ("scale\tc_minor", &[r#"Error @"scale\tc_minor""#]),
        ("scalec_minor", &[r#"Error @"scalec_minor""#]),
        ("scale c_minorx", &[r#"Error @"minorx""#]),
        ("scale c_blues", &[r#"Error @"blues""#]),
        (
            "var x = 1",
            &[r#"Ok Var(VarDef { name: "x", value: "1" }) rest="""#],
        ),
        ("var\tx = 1", &[r#"Error @"var\tx = 1""#]),
        ("varx = 1", &[r#"Error @"varx = 1""#]),
        (
            "var x=1",
            &[r#"Ok Var(VarDef { name: "x", value: "1" }) rest="""#],
        ),
        ("var x", &[r#"Error @"""#]),
        (
            "include ./a.cvg",
            &[r#"Ok Include(IncludeDef { path: "./a.cvg" }) rest="""#],
        ),
        ("include\t./a.cvg", &[r#"Error @"include\t./a.cvg""#]),
        ("include./a.cvg", &[r#"Error @"include./a.cvg""#]),
        ("include", &[r#"Error @"include""#]),
        ("foo", &[r#"Error @"foo""#]),
        ("Device d { port P }", &[r#"Error @"Device d { port P }""#]),
        ("DEVICE d { port P }", &[r#"Error @"DEVICE d { port P }""#]),
        (
            " \n// c\n stop",
            &[r#"Ok Stop(StopCommand { target: None }) rest="""#],
        ),
    ];
    assert_cases(CASES, trace);
}

/// play の対象。`session` は語全体が一致したときだけ session の指定になり、名前が必須。
/// Targets of play. Only the whole word `session` selects a session, and a name must follow.
#[test]
fn play_targets_and_repeat() {
    const CASES: &[Case] = &[
        (
            "play verse",
            &[r#"Ok Play(PlayCommand { target: Scene("verse"), repeat: Once }) rest="""#],
        ),
        ("play\tverse", &[r#"Error @"play\tverse""#]),
        ("play\nverse", &[r#"Error @"play\nverse""#]),
        ("playverse", &[r#"Error @"playverse""#]),
        ("play", &[r#"Error @"play""#]),
        ("play ", &[r#"Error @"""#]),
        (
            "play session song",
            &[r#"Ok Play(PlayCommand { target: Session("song"), repeat: Once }) rest="""#],
        ),
        (
            "play session\tsong",
            &[r#"Ok Play(PlayCommand { target: Session("song"), repeat: Once }) rest="""#],
        ),
        ("play session\nsong", &[r#"Error @"\nsong""#]),
        ("play session", &[r#"Error @"""#]),
        ("play session ", &[r#"Error @"""#]),
        ("play session [loop]", &[r#"Error @"[loop]""#]),
        ("play session[loop]", &[r#"Error @"[loop]""#]),
        (
            "play sessions",
            &[r#"Ok Play(PlayCommand { target: Scene("sessions"), repeat: Once }) rest="""#],
        ),
        (
            "play session_a",
            &[r#"Ok Play(PlayCommand { target: Scene("session_a"), repeat: Once }) rest="""#],
        ),
        (
            "play session1",
            &[r#"Ok Play(PlayCommand { target: Scene("session1"), repeat: Once }) rest="""#],
        ),
        (
            "play my_session",
            &[r#"Ok Play(PlayCommand { target: Scene("my_session"), repeat: Once }) rest="""#],
        ),
        (
            "play sessionx y",
            &[
                r#"Ok Play(PlayCommand { target: Scene("sessionx"), repeat: Once }) rest=" y""#,
                r#"Error @"y""#,
            ],
        ),
        (
            "play session_a [loop]",
            &[r#"Ok Play(PlayCommand { target: Scene("session_a"), repeat: Loop }) rest="""#],
        ),
        (
            "play session_a [repeat 2]",
            &[r#"Ok Play(PlayCommand { target: Scene("session_a"), repeat: Count(2) }) rest="""#],
        ),
        (
            "play session session",
            &[r#"Ok Play(PlayCommand { target: Session("session"), repeat: Once }) rest="""#],
        ),
        (
            "play verse [repeat 4]",
            &[r#"Ok Play(PlayCommand { target: Scene("verse"), repeat: Count(4) }) rest="""#],
        ),
        (
            "play verse [repeat\t4]",
            &[r#"Ok Play(PlayCommand { target: Scene("verse"), repeat: Count(4) }) rest="""#],
        ),
        (
            "play verse [repeat4]",
            &[
                r#"Ok Play(PlayCommand { target: Scene("verse"), repeat: Once }) rest=" [repeat4]""#,
                r#"Error @"[repeat4]""#,
            ],
        ),
        (
            "play verse [repeatx 4]",
            &[
                r#"Ok Play(PlayCommand { target: Scene("verse"), repeat: Once }) rest=" [repeatx 4]""#,
                r#"Error @"[repeatx 4]""#,
            ],
        ),
        (
            "play verse [repeat]",
            &[
                r#"Ok Play(PlayCommand { target: Scene("verse"), repeat: Once }) rest=" [repeat]""#,
                r#"Error @"[repeat]""#,
            ],
        ),
        (
            "play verse [ repeat 4]",
            &[
                r#"Ok Play(PlayCommand { target: Scene("verse"), repeat: Once }) rest=" [ repeat 4]""#,
                r#"Error @"[ repeat 4]""#,
            ],
        ),
        (
            "play verse [loop]",
            &[r#"Ok Play(PlayCommand { target: Scene("verse"), repeat: Loop }) rest="""#],
        ),
        (
            "play verse [loop ]",
            &[
                r#"Ok Play(PlayCommand { target: Scene("verse"), repeat: Once }) rest=" [loop ]""#,
                r#"Error @"[loop ]""#,
            ],
        ),
        (
            "play verse [loopx]",
            &[
                r#"Ok Play(PlayCommand { target: Scene("verse"), repeat: Once }) rest=" [loopx]""#,
                r#"Error @"[loopx]""#,
            ],
        ),
        (
            "play verse[loop]",
            &[r#"Ok Play(PlayCommand { target: Scene("verse"), repeat: Loop }) rest="""#],
        ),
        (
            "play verse [foo]",
            &[
                r#"Ok Play(PlayCommand { target: Scene("verse"), repeat: Once }) rest=" [foo]""#,
                r#"Error @"[foo]""#,
            ],
        ),
        (
            "play session song [repeat 2]",
            &[r#"Ok Play(PlayCommand { target: Session("song"), repeat: Count(2) }) rest="""#],
        ),
        (
            "play session song [loop]",
            &[r#"Ok Play(PlayCommand { target: Session("song"), repeat: Loop }) rest="""#],
        ),
        (
            "play repeat",
            &[r#"Ok Play(PlayCommand { target: Scene("repeat"), repeat: Once }) rest="""#],
        ),
        (
            "play loop",
            &[r#"Ok Play(PlayCommand { target: Scene("loop"), repeat: Once }) rest="""#],
        ),
    ];
    assert_cases(CASES, trace);
}

/// tempo / mute と解釈できない行は、その語を clip 名として読む。
/// Lines that do not parse as tempo / mute are read as clip names.
#[test]
fn scene_entries() {
    const CASES: &[Case] = &[
        (
            "scene s {\ntempo 120\n}",
            &[r#"Ok Scene(SceneDef { name: "s", entries: [Tempo(Absolute(120))] }) rest="""#],
        ),
        (
            "scene s {\ntempo +5\n}",
            &[r#"Ok Scene(SceneDef { name: "s", entries: [Tempo(Relative(5))] }) rest="""#],
        ),
        (
            "scene s {\ntempo\t+5\n}",
            &[r#"Ok Scene(SceneDef { name: "s", entries: [Tempo(Relative(5))] }) rest="""#],
        ),
        (
            "scene s {\ntempo\n120\n}",
            &[r#"Ok Scene(SceneDef { name: "s", entries: [Tempo(Absolute(120))] }) rest="""#],
        ),
        (
            "scene s {\ntempo abc\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "tempo", weight: 1 }], probability: None, muted: false }, Clip { candidates: [ShuffleCandidate { clip: "abc", weight: 1 }], probability: None, muted: false }] }) rest="""#,
            ],
        ),
        (
            "scene s {\ntempo\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "tempo", weight: 1 }], probability: None, muted: false }] }) rest="""#,
            ],
        ),
        (
            "scene s {\ntempox\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "tempox", weight: 1 }], probability: None, muted: false }] }) rest="""#,
            ],
        ),
        (
            "scene s {\ntempo120\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "tempo120", weight: 1 }], probability: None, muted: false }] }) rest="""#,
            ],
        ),
        (
            "scene s {\ntempo_a\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "tempo_a", weight: 1 }], probability: None, muted: false }] }) rest="""#,
            ],
        ),
        (
            "scene s {\ntempo | drums\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "tempo", weight: 1 }, ShuffleCandidate { clip: "drums", weight: 1 }], probability: None, muted: false }] }) rest="""#,
            ],
        ),
        (
            "scene s {\nmute drums\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "drums", weight: 1 }], probability: None, muted: true }] }) rest="""#,
            ],
        ),
        (
            "scene s {\nmute\tdrums\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "drums", weight: 1 }], probability: None, muted: true }] }) rest="""#,
            ],
        ),
        (
            "scene s {\nmute\n drums\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "mute", weight: 1 }], probability: None, muted: false }, Clip { candidates: [ShuffleCandidate { clip: "drums", weight: 1 }], probability: None, muted: false }] }) rest="""#,
            ],
        ),
        (
            "scene s {\nmute\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "mute", weight: 1 }], probability: None, muted: false }] }) rest="""#,
            ],
        ),
        (
            "scene s {\nmutex\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "mutex", weight: 1 }], probability: None, muted: false }] }) rest="""#,
            ],
        ),
        (
            "scene s {\nmute_drum\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "mute_drum", weight: 1 }], probability: None, muted: false }] }) rest="""#,
            ],
        ),
        ("scene s {\nmute | drums\n}", &[r#"Error @"| drums\n}""#]),
        (
            "scene s {\nmute mute\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "mute", weight: 1 }], probability: None, muted: true }] }) rest="""#,
            ],
        ),
        ("scene s {\nmute tempo 120\n}", &[r#"Error @"120\n}""#]),
        (
            "scene s {\nmute drums | bass 5\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "drums", weight: 1 }, ShuffleCandidate { clip: "bass", weight: 1 }], probability: Some(5), muted: true }] }) rest="""#,
            ],
        ),
        ("scene s {\nmute 5\n}", &[r#"Error @"5\n}""#]),
        (
            "scene s {\nunmute drums\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "unmute", weight: 1 }], probability: None, muted: false }, Clip { candidates: [ShuffleCandidate { clip: "drums", weight: 1 }], probability: None, muted: false }] }) rest="""#,
            ],
        ),
        (
            "scene s {\nplay verse\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "play", weight: 1 }], probability: None, muted: false }, Clip { candidates: [ShuffleCandidate { clip: "verse", weight: 1 }], probability: None, muted: false }] }) rest="""#,
            ],
        ),
        (
            "scene s {\ndrums\ntempo +5\nmute bass\n}",
            &[
                r#"Ok Scene(SceneDef { name: "s", entries: [Clip { candidates: [ShuffleCandidate { clip: "drums", weight: 1 }], probability: None, muted: false }, Tempo(Relative(5)), Clip { candidates: [ShuffleCandidate { clip: "bass", weight: 1 }], probability: None, muted: true }] }) rest="""#,
            ],
        ),
        ("scene s {\n[loop]\n}", &[r#"Error @"[loop]\n}""#]),
    ];
    assert_cases(CASES, trace);
}

/// session の [repeat N] / [loop]。
/// [repeat N] / [loop] in a session.
#[test]
fn session_entry_modifiers() {
    const CASES: &[Case] = &[
        (
            "session s {\n v\n}",
            &[
                r#"Ok Session(SessionDef { name: "s", entries: [SessionEntry { scene: "v", repeat: Once }] }) rest="""#,
            ],
        ),
        (
            "session s {\n v [repeat 3]\n}",
            &[
                r#"Ok Session(SessionDef { name: "s", entries: [SessionEntry { scene: "v", repeat: Count(3) }] }) rest="""#,
            ],
        ),
        (
            "session s {\n v [ repeat 3 ]\n}",
            &[
                r#"Ok Session(SessionDef { name: "s", entries: [SessionEntry { scene: "v", repeat: Count(3) }] }) rest="""#,
            ],
        ),
        (
            "session s {\n v [repeat\n3]\n}",
            &[
                r#"Ok Session(SessionDef { name: "s", entries: [SessionEntry { scene: "v", repeat: Count(3) }] }) rest="""#,
            ],
        ),
        ("session s {\n v [repeat3]\n}", &[r#"Error @"3]\n}""#]),
        ("session s {\n v [repeatx 3]\n}", &[r#"Error @"x 3]\n}""#]),
        ("session s {\n v [repeat]\n}", &[r#"Error @"]\n}""#]),
        (
            "session s {\n v [loop]\n}",
            &[
                r#"Ok Session(SessionDef { name: "s", entries: [SessionEntry { scene: "v", repeat: Loop }] }) rest="""#,
            ],
        ),
        (
            "session s {\n v [ loop ]\n}",
            &[
                r#"Ok Session(SessionDef { name: "s", entries: [SessionEntry { scene: "v", repeat: Loop }] }) rest="""#,
            ],
        ),
        ("session s {\n v [loopx]\n}", &[r#"Error @"x]\n}""#]),
        ("session s {\n v [loop 3]\n}", &[r#"Error @"3]\n}""#]),
        ("session s {\n v [foo]\n}", &[r#"Error @"foo]\n}""#]),
        ("session s {\n v []\n}", &[r#"Error @"]\n}""#]),
        ("session s {\n v [bars 3]\n}", &[r#"Error @"bars 3]\n}""#]),
        (
            "session s {\n v[repeat 3] w\n}",
            &[
                r#"Ok Session(SessionDef { name: "s", entries: [SessionEntry { scene: "v", repeat: Count(3) }, SessionEntry { scene: "w", repeat: Once }] }) rest="""#,
            ],
        ),
        (
            "session s {\n repeat [repeat 2]\n}",
            &[
                r#"Ok Session(SessionDef { name: "s", entries: [SessionEntry { scene: "repeat", repeat: Count(2) }] }) rest="""#,
            ],
        ),
        (
            "session s {\n loop [loop]\n}",
            &[
                r#"Ok Session(SessionDef { name: "s", entries: [SessionEntry { scene: "loop", repeat: Loop }] }) rest="""#,
            ],
        ),
    ];
    assert_cases(CASES, trace);
}

/// device の port / transport。
/// port / transport in a device.
#[test]
fn device_entries() {
    const CASES: &[Case] = &[
        (
            "device d {\n port P\n}",
            &[r#"Ok Device(DeviceDef { name: "d", port: "P", transport: true }) rest="""#],
        ),
        (
            "device d {\n port\tP\n}",
            &[r#"Ok Device(DeviceDef { name: "d", port: "P", transport: true }) rest="""#],
        ),
        ("device d {\n portX\n}", &[r#"Error @"X\n}""#]),
        ("device d {\n port_x y\n}", &[r#"Error @"_x y\n}""#]),
        ("device d {\n port\n P\n}", &[r#"Error @"\n P\n}""#]),
        ("device d {\n port \n}", &[r#"Error @"\n}""#]),
        (
            "device d {\n port transport true\n}",
            &[
                r#"Ok Device(DeviceDef { name: "d", port: "transport true", transport: true }) rest="""#,
            ],
        ),
        (
            "device d {\n transport true\n port P\n}",
            &[r#"Ok Device(DeviceDef { name: "d", port: "P", transport: true }) rest="""#],
        ),
        (
            "device d {\n port P\n transport false\n}",
            &[r#"Ok Device(DeviceDef { name: "d", port: "P", transport: false }) rest="""#],
        ),
        (
            "device d {\n transport\tfalse\n port P\n}",
            &[r#"Ok Device(DeviceDef { name: "d", port: "P", transport: false }) rest="""#],
        ),
        (
            "device d {\n transport maybe\n port P\n}",
            &[r#"Error @"transport maybe\n por""#],
        ),
        (
            "device d {\n transport truex\n port P\n}",
            &[r#"Error @"x\n port P\n}""#],
        ),
        (
            "device d {\n transportx true\n port P\n}",
            &[r#"Error @"transportx true\n por""#],
        ),
        (
            "device d {\n transport\n port P\n}",
            &[r#"Error @"transport\n port P\n}""#],
        ),
        (
            "device d {\n transport true\n}",
            &[r#"Error @"transport true\n}""#],
        ),
        (
            "device d {\n port A\n port B\n}",
            &[r#"Error @"port B\n}""#],
        ),
        (
            "device d {\n transport true\n transport true\n port P\n}",
            &[r#"Error @"transport true\n port""#],
        ),
        ("device d {\n foo bar\n}", &[r#"Error @"foo bar\n}""#]),
        ("device d {\n Port P\n}", &[r#"Error @"Port P\n}""#]),
        ("device d {\n\n}", &[r#"Error @"}""#]),
        ("device d { port }", &[r#"Error @"}""#]),
    ];
    assert_cases(CASES, trace);
}

/// instrument のプロパティ。`var` の直後だけは空白が無くても受理する。
/// Properties of an instrument. Only `var` is accepted without a following space.
#[test]
fn instrument_properties() {
    const CASES: &[Case] = &[
        (
            "instrument i {\ndevice d\nchannel 1\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=None/None/None cc=[] vars=[] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice\nd\nchannel\n1\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=None/None/None cc=[] vars=[] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndeviced\nchannel 1\n}",
            &[r#"Error @"deviced\nchannel 1\n}""#],
        ),
        (
            "instrument i {\ndevices d\nchannel 1\n}",
            &[r#"Error @"devices d\nchannel 1\n""#],
        ),
        (
            "instrument i {\ndevice d\nchannel ch\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=None/None/None cc=[] vars=[] refs=["ch"] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel10\n}",
            &[r#"Error @"channel10\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannelx 1\n}",
            &[r#"Error @"channelx 1\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 0\n}",
            &[r#"Failure @"\nchannel 0\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 17\n}",
            &[r#"Failure @"\nchannel 17\n}""#],
        ),
        ("instrument i {\ndevice d\n}", &[r#"Failure @"""#]),
        ("instrument i {\nchannel 1\n}", &[r#"Failure @"""#]),
        ("instrument i {\n\n}", &[r#"Failure @"""#]),
        (
            "instrument i {\ndevice d\nchannel 1\nnote c3\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=Some((C, 3)) gate=None/None vel=None/None/None cc=[] vars=[] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nnote cs3\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=Some((Cs, 3)) gate=None/None vel=None/None/None cc=[] vars=[] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nnote zz\n}",
            &[r#"Error @"note zz\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nnotec3\n}",
            &[r#"Error @"notec3\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nnotes c3\n}",
            &[r#"Error @"notes c3\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\ngate_normal 80\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=Some(80)/None vel=None/None/None cc=[] vars=[] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\ngate_normal g\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=Some(0)/None vel=None/None/None cc=[] vars=[] refs=["g"] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\ngate_normal80\n}",
            &[r#"Error @"gate_normal80\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\ngate_normalx 80\n}",
            &[r#"Error @"gate_normalx 80\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\ngate 80\n}",
            &[r#"Error @"gate 80\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\ngate_staccato 40\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/Some(40) vel=None/None/None cc=[] vars=[] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\ngate_staccato g\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/Some(0) vel=None/None/None cc=[] vars=[] refs=["g"] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\ngate_staccatox 40\n}",
            &[r#"Error @"gate_staccatox 40\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvelocity_normal 1\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=Some(1)/None/None cc=[] vars=[] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvelocity_normal v\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=Some(0)/None/None cc=[] vars=[] refs=["v"] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvelocity_normalx 1\n}",
            &[r#"Error @"velocity_normalx 1\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvelocity_accent 2\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=None/Some(2)/None cc=[] vars=[] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvelocity_accent v\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=None/Some(0)/None cc=[] vars=[] refs=["v"] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvelocity_accentx 2\n}",
            &[r#"Error @"velocity_accentx 2\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvelocity_ghost 3\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=None/None/Some(3) cc=[] vars=[] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvelocity_ghost v\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=None/None/Some(0) cc=[] vars=[] refs=["v"] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvelocity_ghostx 3\n}",
            &[r#"Error @"velocity_ghostx 3\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvelocity 3\n}",
            &[r#"Error @"velocity 3\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\ncc cutoff 74\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=None/None/None cc=[("cutoff", 74, None)] vars=[] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\ncc cutoff n\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=None/None/None cc=[("cutoff", 0, Some("n"))] vars=[] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\ncc cutoff\n}",
            &[r#"Error @"cc cutoff\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\ncccutoff 74\n}",
            &[r#"Error @"cccutoff 74\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nccx cutoff 74\n}",
            &[r#"Error @"ccx cutoff 74\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvar x = 1\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=None/None/None cc=[] vars=["x=1"] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvarx = 1\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=None/None/None cc=[] vars=["x=1"] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvar\tx = 1\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=None/None/None cc=[] vars=["x=1"] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvar = 1\n}",
            &[r#"Error @"var = 1\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvariable = 1\n}",
            &[
                r#"Ok Instrument i device=d ch=1 note=None gate=None/None vel=None/None/None cc=[] vars=["iable=1"] refs=[] rest="""#,
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nvar note = 1\n}",
            &[r#"Error @"var note = 1\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nuse k\n}",
            &[r#"Error @"use k\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nport P\n}",
            &[r#"Error @"port P\n}""#],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nfoo 1\n}",
            &[r#"Error @"foo 1\n}""#],
        ),
    ];
    assert_cases(CASES, trace);
}

/// kit の device と、各楽器のプロパティ。
/// The device of a kit and the properties of its instruments.
#[test]
fn kit_properties() {
    const CASES: &[Case] = &[
        (
            "kit k {\n device d\n bd { channel 10, note c2 }\n}",
            &[
                r#"Ok Kit k device=d ["bd ch=10 note=C2 gate=None/None vel=None/None/None"] rest="""#,
            ],
        ),
        (
            "kit k {\n device d\n bd { channel 10\n note c2 }\n}",
            &[
                r#"Ok Kit k device=d ["bd ch=10 note=C2 gate=None/None vel=None/None/None"] rest="""#,
            ],
        ),
        (
            "kit k {\n device d\n bd { channel ch, note c2 }\n}",
            &[r#"Ok Kit k device=d ["bd ch=1 note=C2 gate=None/None vel=None/None/None"] rest="""#],
        ),
        (
            "kit k {\n device d\n bd { channel10, note c2 }\n}",
            &[r#"Error @", note c2 }\n}""#],
        ),
        (
            "kit k {\n device d\n bd { channelx 10, note c2 }\n}",
            &[r#"Error @"10, note c2 }\n}""#],
        ),
        (
            "kit k {\n device d\n bd { channel 0, note c2 }\n}",
            &[r#"Failure @"\n}""#],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note zz }\n}",
            &[r#"Error @"note zz }\n}""#],
        ),
        (
            "kit k {\n device d\n bd { channel 10 }\n}",
            &[r#"Failure @"\n}""#],
        ),
        (
            "kit k {\n device d\n bd { note c2 }\n}",
            &[r#"Failure @"\n}""#],
        ),
        ("kit k {\n device d\n bd {  }\n}", &[r#"Error @"}\n}""#]),
        (
            "kit k {\n device d\n bd { channel 10, note c2, gate_normal 80 }\n}",
            &[
                r#"Ok Kit k device=d ["bd ch=10 note=C2 gate=Some(80)/None vel=None/None/None"] rest="""#,
            ],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, gate_normal g }\n}",
            &[
                r#"Ok Kit k device=d ["bd ch=10 note=C2 gate=Some(0)/None vel=None/None/None"] rest="""#,
            ],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, gate_normalx 80 }\n}",
            &[r#"Error @"gate_normalx 80 }\n}""#],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, gate_staccato 40 }\n}",
            &[
                r#"Ok Kit k device=d ["bd ch=10 note=C2 gate=None/Some(40) vel=None/None/None"] rest="""#,
            ],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, gate_staccato g }\n}",
            &[
                r#"Ok Kit k device=d ["bd ch=10 note=C2 gate=None/Some(0) vel=None/None/None"] rest="""#,
            ],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, velocity_normal 1 }\n}",
            &[
                r#"Ok Kit k device=d ["bd ch=10 note=C2 gate=None/None vel=Some(1)/None/None"] rest="""#,
            ],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, velocity_normal v }\n}",
            &[
                r#"Ok Kit k device=d ["bd ch=10 note=C2 gate=None/None vel=Some(0)/None/None"] rest="""#,
            ],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, velocity_accent 2 }\n}",
            &[
                r#"Ok Kit k device=d ["bd ch=10 note=C2 gate=None/None vel=None/Some(2)/None"] rest="""#,
            ],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, velocity_accent v }\n}",
            &[
                r#"Ok Kit k device=d ["bd ch=10 note=C2 gate=None/None vel=None/Some(0)/None"] rest="""#,
            ],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, velocity_ghost 3 }\n}",
            &[
                r#"Ok Kit k device=d ["bd ch=10 note=C2 gate=None/None vel=None/None/Some(3)"] rest="""#,
            ],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, velocity_ghost v }\n}",
            &[
                r#"Ok Kit k device=d ["bd ch=10 note=C2 gate=None/None vel=None/None/Some(0)"] rest="""#,
            ],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, velocity 3 }\n}",
            &[r#"Error @"velocity 3 }\n}""#],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, foo 1 }\n}",
            &[r#"Error @"foo 1 }\n}""#],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, cc cutoff 74 }\n}",
            &[r#"Error @"cc cutoff 74 }\n}""#],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, var x = 1 }\n}",
            &[r#"Error @"var x = 1 }\n}""#],
        ),
        (
            "kit k {\n device d\n bd { channel 10, note c2, device d }\n}",
            &[r#"Error @"device d }\n}""#],
        ),
        (
            "kit k {\n devices d\n bd { channel 10, note c2 }\n}",
            &[r#"Error @"s d\n bd { channel 10""#],
        ),
        (
            "kit k {\n deviced\n bd { channel 10, note c2 }\n}",
            &[r#"Error @"d\n bd { channel 10, ""#],
        ),
        (
            "kit k {\n device\n d\n bd { channel 10, note c2 }\n}",
            &[
                r#"Ok Kit k device=d ["bd ch=10 note=C2 gate=None/None vel=None/None/None"] rest="""#,
            ],
        ),
        (
            "kit k {\n bd { channel 10, note c2 }\n}",
            &[r#"Error @"bd { channel 10, not""#],
        ),
        ("kit k {\n device d\n}", &[r#"Error @"}""#]),
        (
            "kit k {\n device d\n channel { channel 10, note c2 }\n}",
            &[
                r#"Ok Kit k device=d ["channel ch=10 note=C2 gate=None/None vel=None/None/None"] rest="""#,
            ],
        ),
    ];
    assert_cases(CASES, trace);
}

/// clip の [bars] / [time] / [scale] / [>>] / [<<]。
/// [bars] / [time] / [scale] / [>>] / [<<] of a clip.
#[test]
fn clip_options() {
    const CASES: &[Case] = &[
        (
            "clip c  {\n bass c:3:4\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 pitched lines=["bass:1 arps=[]"] rest="""#,
            ],
        ),
        (
            "clip c [bars 4] {\n bass c:3:4\n}",
            &[
                r#"Ok Clip c bars=Some(4) time=None scale=None shift=0 pitched lines=["bass:1 arps=[]"] rest="""#,
            ],
        ),
        (
            "clip c [ bars 4 ] {\n bass c:3:4\n}",
            &[
                r#"Ok Clip c bars=Some(4) time=None scale=None shift=0 pitched lines=["bass:1 arps=[]"] rest="""#,
            ],
        ),
        (
            "clip c [bars\n4] {\n bass c:3:4\n}",
            &[
                r#"Ok Clip c bars=Some(4) time=None scale=None shift=0 pitched lines=["bass:1 arps=[]"] rest="""#,
            ],
        ),
        (
            "clip c [bars4] {\n bass c:3:4\n}",
            &[r#"Error @"[bars4] {\n bass c:3:""#],
        ),
        (
            "clip c [barsx 4] {\n bass c:3:4\n}",
            &[r#"Error @"[barsx 4] {\n bass c:""#],
        ),
        (
            "clip c [bar 4] {\n bass c:3:4\n}",
            &[r#"Error @"[bar 4] {\n bass c:3:""#],
        ),
        (
            "clip c [bars] {\n bass c:3:4\n}",
            &[r#"Error @"[bars] {\n bass c:3:4""#],
        ),
        (
            "clip c [time 3/4] {\n bass c:3:4\n}",
            &[
                r#"Ok Clip c bars=None time=Some((3, 4)) scale=None shift=0 pitched lines=["bass:1 arps=[]"] rest="""#,
            ],
        ),
        (
            "clip c [timex 3/4] {\n bass c:3:4\n}",
            &[r#"Error @"[timex 3/4] {\n bass ""#],
        ),
        (
            "clip c [time3/4] {\n bass c:3:4\n}",
            &[r#"Error @"[time3/4] {\n bass c:""#],
        ),
        (
            "clip c [time 3] {\n bass c:3:4\n}",
            &[r#"Error @"[time 3] {\n bass c:3""#],
        ),
        (
            "clip c [scale c_minor] {\n bass c:3:4\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=Some((C, Minor)) shift=0 pitched lines=["bass:1 arps=[]"] rest="""#,
            ],
        ),
        (
            "clip c [scalex c_minor] {\n bass c:3:4\n}",
            &[r#"Error @"[scalex c_minor] {\n ""#],
        ),
        (
            "clip c [scale c_blues] {\n bass c:3:4\n}",
            &[r#"Error @"[scale c_blues] {\n b""#],
        ),
        (
            "clip c [>>] {\n bass c:3:4\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=1 pitched lines=["bass:1 arps=[]"] rest="""#,
            ],
        ),
        (
            "clip c [<<] {\n bass c:3:4\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=-1 pitched lines=["bass:1 arps=[]"] rest="""#,
            ],
        ),
        (
            "clip c [>> <<] {\n bass c:3:4\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 pitched lines=["bass:1 arps=[]"] rest="""#,
            ],
        ),
        (
            "clip c [>>>>] {\n bass c:3:4\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=2 pitched lines=["bass:1 arps=[]"] rest="""#,
            ],
        ),
        (
            "clip c [>> >>] [>>] {\n bass c:3:4\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=3 pitched lines=["bass:1 arps=[]"] rest="""#,
            ],
        ),
        (
            "clip c [>] {\n bass c:3:4\n}",
            &[r#"Error @"[>] {\n bass c:3:4\n}""#],
        ),
        (
            "clip c [>> foo] {\n bass c:3:4\n}",
            &[r#"Error @"[>> foo] {\n bass c:3""#],
        ),
        (
            "clip c [] {\n bass c:3:4\n}",
            &[r#"Error @"[] {\n bass c:3:4\n}""#],
        ),
        (
            "clip c [bars 1] [time 3/4] [scale c_minor] [<<] {\n bass c:3:4\n}",
            &[
                r#"Ok Clip c bars=Some(1) time=Some((3, 4)) scale=Some((C, Minor)) shift=-1 pitched lines=["bass:1 arps=[]"] rest="""#,
            ],
        ),
        (
            "clip c [bars 1] [bars 2] {\n bass c:3:4\n}",
            &[
                r#"Ok Clip c bars=Some(2) time=None scale=None shift=0 pitched lines=["bass:1 arps=[]"] rest="""#,
            ],
        ),
        (
            "clip c [tempo 3] {\n bass c:3:4\n}",
            &[r#"Error @"[tempo 3] {\n bass c:""#],
        ),
        (
            "clip c [>> bars 4] {\n bass c:3:4\n}",
            &[r#"Error @"[>> bars 4] {\n bass ""#],
        ),
    ];
    assert_cases(CASES, trace);
}

/// arp(方向:音価)。`arp(` まで読めたら、以降の誤りは `Failure` になる。
/// arp(direction:step). Once `arp(` is read, any mistake is a `Failure`.
#[test]
fn arpeggio() {
    const CASES: &[Case] = &[
        (
            "clip c {\n lead cm7:4:1 arp(up:8)\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 pitched lines=["lead:1 arps=[(Up, 8, false)]"] rest="""#,
            ],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(down:8)\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 pitched lines=["lead:1 arps=[(Down, 8, false)]"] rest="""#,
            ],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(updown:8)\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 pitched lines=["lead:1 arps=[(UpDown, 8, false)]"] rest="""#,
            ],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(random:8)\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 pitched lines=["lead:1 arps=[(Random, 8, false)]"] rest="""#,
            ],
        ),
        (
            "clip c {\n lead cm7:4:1 arp( up : 16. )\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 pitched lines=["lead:1 arps=[(Up, 16, true)]"] rest="""#,
            ],
        ),
        (
            "clip c {\n lead cm7:4:1 arp (up:8)\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 pitched lines=["lead:1 arps=[(Up, 8, false)]"] rest="""#,
            ],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(up)\n}",
            &[r#"Failure @"arp(up)\n}""#],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(up,8)\n}",
            &[r#"Failure @"arp(up,8)\n}""#],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(up:)\n}",
            &[r#"Failure @"arp(up:)\n}""#],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(up:0)\n}",
            &[r#"Failure @"arp(up:0)\n}""#],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(upx:8)\n}",
            &[r#"Failure @"arp(upx:8)\n}""#],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(updownx:8)\n}",
            &[r#"Failure @"arp(updownx:8)\n}""#],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(downup:8)\n}",
            &[r#"Failure @"arp(downup:8)\n}""#],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(randomx:8)\n}",
            &[r#"Failure @"arp(randomx:8)\n}""#],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(up8)\n}",
            &[r#"Failure @"arp(up8)\n}""#],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(up 8)\n}",
            &[r#"Failure @"arp(up 8)\n}""#],
        ),
        (
            "clip c {\n lead cm7:4:1 arp()\n}",
            &[r#"Failure @"arp()\n}""#],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(foo:8)\n}",
            &[r#"Failure @"arp(foo:8)\n}""#],
        ),
        (
            "clip c {\n lead cm7:4:1 arp(UP:8)\n}",
            &[r#"Failure @"arp(UP:8)\n}""#],
        ),
        (
            "clip c {\n lead cm7:4:1 arpx(up:8)\n}",
            &[r#"Error @"(up:8)\n}""#],
        ),
        (
            "clip c {\n lead cm7:4:1 arp\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 pitched lines=["lead:1 arps=[]"] rest="""#,
            ],
        ),
    ];
    assert_cases(CASES, trace);
}

/// ドラム clip の use / resolution。
/// use / resolution in a drum clip.
#[test]
fn drum_clip_body() {
    const CASES: &[Case] = &[
        (
            "clip c {\n use k\n resolution 16\n bd x...x...x...x...\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 drum kit=k res=16 rows=["bd"] rest="""#,
            ],
        ),
        (
            "clip c {\n use\tk\n resolution 16\n}",
            &[r#"Error @"16\n}""#],
        ),
        (
            "clip c {\n use\nk\n resolution 16\n}",
            &[r#"Error @"16\n}""#],
        ),
        ("clip c {\n usek\n resolution 16\n}", &[r#"Error @"16\n}""#]),
        (
            "clip c {\n used k\n resolution 16\n}",
            &[r#"Error @"16\n}""#],
        ),
        (
            "clip c {\n use k resolution 16\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 drum kit=k res=16 rows=[] rest="""#,
            ],
        ),
        (
            "clip c {\n use k\n resolution\t16\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 drum kit=k res=16 rows=[] rest="""#,
            ],
        ),
        ("clip c {\n use k\n resolution16\n}", &[r#"Error @"16\n}""#]),
        (
            "clip c {\n use k\n resolutionx 16\n}",
            &[r#"Error @"x 16\n}""#],
        ),
        ("clip c {\n use k\n resolution\n}", &[r#"Error @"}""#]),
        (
            "clip c {\n use k\n resolution 2\n}",
            &[r#"Failure @"2\n}""#],
        ),
        ("clip c {\n use k\n bd x...\n}", &[r#"Error @"bd x...\n}""#]),
        (
            "clip c {\n resolution 16\n use k\n}",
            &[r#"Error @"16\n use k\n}""#],
        ),
        (
            "clip c {\n use /**/ k\n resolution 16\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 drum kit=k res=16 rows=[] rest="""#,
            ],
        ),
        (
            "clip c {\n use k\n resolution 16\n use x...x...x...x...\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 drum kit=k res=16 rows=["use"] rest="""#,
            ],
        ),
        ("clip c {\n use c:3:4\n}", &[r#"Error @":3:4\n}""#]),
        (
            "clip c {\n resolution c:3:4\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 pitched lines=["resolution:1 arps=[]"] rest="""#,
            ],
        ),
        (
            "clip c {\n bass c:3:4\n resolution c:3:4\n}",
            &[
                r#"Ok Clip c bars=None time=None scale=None shift=0 pitched lines=["bass:1 arps=[]", "resolution:1 arps=[]"] rest="""#,
            ],
        ),
    ];
    assert_cases(CASES, trace);
}

/// 構文エラーの範囲とメッセージ。
/// Spans and messages of syntax errors.
#[test]
fn diagnostic_messages() {
    const CASES: &[Case] = &[
        (
            "device !",
            &[
                "blocks=0",
                "0..8 device ブロックの構文エラー: '!' 付近で解釈に失敗しました",
            ],
        ),
        (
            "instrument !",
            &[
                "blocks=0",
                "0..12 instrument ブロックの構文エラー: '!' 付近で解釈に失敗しました",
            ],
        ),
        (
            "kit !",
            &[
                "blocks=0",
                "0..5 kit ブロックの構文エラー: '!' 付近で解釈に失敗しました",
            ],
        ),
        (
            "clip !",
            &[
                "blocks=0",
                "0..6 clip ブロックの構文エラー: '!' 付近で解釈に失敗しました",
            ],
        ),
        (
            "scene !",
            &[
                "blocks=0",
                "0..7 scene ブロックの構文エラー: '!' 付近で解釈に失敗しました",
            ],
        ),
        (
            "session !",
            &[
                "blocks=0",
                "0..9 session ブロックの構文エラー: '!' 付近で解釈に失敗しました",
            ],
        ),
        (
            "tempo !",
            &[
                "blocks=0",
                "0..7 tempo ブロックの構文エラー: '!' 付近で解釈に失敗しました",
            ],
        ),
        (
            "scale !",
            &[
                "blocks=0",
                "0..7 scale ブロックの構文エラー: '!' 付近で解釈に失敗しました",
            ],
        ),
        (
            "var !",
            &[
                "blocks=0",
                "0..5 var ブロックの構文エラー: '!' 付近で解釈に失敗しました",
            ],
        ),
        ("include !", &["blocks=1"]),
        (
            "play !",
            &[
                "blocks=0",
                "0..6 play ブロックの構文エラー: '!' 付近で解釈に失敗しました",
            ],
        ),
        (
            "stop !",
            &["blocks=1", "5..6 構文エラー: '!' を解釈できませんでした"],
        ),
        (
            "pause !",
            &["blocks=1", "6..7 構文エラー: '!' を解釈できませんでした"],
        ),
        (
            "resume !",
            &["blocks=1", "7..8 構文エラー: '!' を解釈できませんでした"],
        ),
        (
            "mute !",
            &[
                "blocks=0",
                "0..6 mute ブロックの構文エラー: '!' 付近で解釈に失敗しました",
            ],
        ),
        (
            "unmute !",
            &[
                "blocks=0",
                "0..8 unmute ブロックの構文エラー: '!' 付近で解釈に失敗しました",
            ],
        ),
        (
            "foo bar",
            &[
                "blocks=0",
                "0..7 構文エラー: 'foo bar' を解釈できませんでした",
            ],
        ),
        (
            "stopfoo",
            &["blocks=1", "4..7 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "devicefoo { }",
            &[
                "blocks=0",
                "0..13 device ブロックの構文エラー: 'devicefoo { }' 付近で解釈に失敗しました",
            ],
        ),
        ("play session_a", &["blocks=1"]),
        (
            "play session [loop]",
            &[
                "blocks=0",
                "0..19 play ブロックの構文エラー: '[loop]' 付近で解釈に失敗しました",
            ],
        ),
        (
            "session s {\n v [repeatx 3]\n}",
            &[
                "blocks=0",
                "0..28 session ブロックの構文エラー: 'x 3]' 付近で解釈に失敗しました",
            ],
        ),
        (
            "device d {\n transport maybe\n}",
            &[
                "blocks=0",
                "0..29 device ブロックの構文エラー: 'transport maybe' 付近で解釈に失敗しました",
            ],
        ),
        (
            "instrument i {\ndevice d\nchannel 1\nfoo 1\n}",
            &[
                "blocks=0",
                "0..15 instrument ブロックの構文エラー: 'foo 1' 付近で解釈に失敗しました",
                "15..41 device ブロックの構文エラー: 'channel 1' 付近で解釈に失敗しました",
            ],
        ),
        (
            "scene s {\n[loop]\n}",
            &[
                "blocks=0",
                "0..18 scene ブロックの構文エラー: '[loop]' 付近で解釈に失敗しました",
            ],
        ),
        (
            "kit k {\n device d\n bd { foo 1 }\n}",
            &[
                "blocks=0",
                "0..9 kit ブロックの構文エラー: '1 }' 付近で解釈に失敗しました",
                "9..33 device ブロックの構文エラー: 'bd { foo 1 }' 付近で解釈に失敗しました",
            ],
        ),
        (
            "clip c [barsx 4] {\n bass c:3:4\n}",
            &[
                "blocks=0",
                "0..32 clip ブロックの構文エラー: '[barsx 4] {' 付近で解釈に失敗しました",
            ],
        ),
    ];
    assert_cases(CASES, diagnostics);
}

/// 構文エラーの後、次に認識するキーワードの行から解析を再開する。
/// After a syntax error, parsing resumes at the next recognized keyword line.
#[test]
fn recovery_points() {
    const CASES: &[Case] = &[
        (
            "foo\ndevice d { port P }",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\ninstrument i { device d channel 1 }",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\nkit k {\n device d\n bd { channel 1, note c2 }\n}",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\nclip c  {\n bass c:3:4\n}",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\nscene s { a }",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\nsession s { a }",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\ntempo 120",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\nscale c_minor",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\nvar x = 1",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\ninclude ./a.cvg",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\nplay verse",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\nstop",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\nstopfoo",
            &[
                "blocks=1",
                "0..4 構文エラー: 'foo' を解釈できませんでした",
                "8..11 構文エラー: 'foo' を解釈できませんでした",
            ],
        ),
        (
            "foo\ndevice\td",
            &["blocks=0", "0..12 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\n  tempo 120",
            &["blocks=1", "0..6 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\nunknown",
            &["blocks=0", "0..11 構文エラー: 'foo' を解釈できませんでした"],
        ),
    ];
    assert_cases(CASES, diagnostics);
}

/// 再生制御の pause / resume / mute / unmute の行からも解析を再開する。
/// pause / resume は stop と同じく空白なしの前方一致、mute / unmute は直後の空白が必須。
/// Parsing also resumes at pause / resume / mute / unmute lines. Like stop, pause / resume
/// match as bare prefixes, while mute / unmute require a following space.
#[test]
fn recovery_points_playback_commands() {
    const CASES: &[Case] = &[
        (
            "foo\npause",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\nresume verse",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\nmute drums",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\nunmute drums",
            &["blocks=1", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\npause\nstop",
            &["blocks=2", "0..4 構文エラー: 'foo' を解釈できませんでした"],
        ),
        (
            "foo\npausefoo",
            &[
                "blocks=1",
                "0..4 構文エラー: 'foo' を解釈できませんでした",
                "9..12 構文エラー: 'foo' を解釈できませんでした",
            ],
        ),
        (
            "foo\nmutex",
            &["blocks=0", "0..9 構文エラー: 'foo' を解釈できませんでした"],
        ),
    ];
    assert_cases(CASES, diagnostics);
}

/// 変数名に使えない語。
/// Words that cannot be used as variable names.
const RESERVED: [&str; 33] = [
    "device",
    "instrument",
    "kit",
    "clip",
    "scene",
    "session",
    "include",
    "tempo",
    "play",
    "stop",
    "pause",
    "resume",
    "mute",
    "unmute",
    "var",
    "port",
    "channel",
    "note",
    "gate_normal",
    "gate_staccato",
    "velocity_normal",
    "velocity_accent",
    "velocity_ghost",
    "cc",
    "use",
    "resolution",
    "arp",
    "bars",
    "time",
    "scale",
    "repeat",
    "loop",
    "transport",
];

/// 予約語はトップレベルでも instrument 内でも変数名にできない。
/// Reserved words cannot name a variable, at the top level or in an instrument.
#[test]
fn reserved_words_are_rejected_as_variable_names() {
    for word in RESERVED {
        let source = format!("var {word} = 1");
        assert_eq!(
            trace(&source),
            [format!("Error @{:?}", format!("{word} = 1"))],
            "{word}"
        );

        let source = format!("instrument i {{\nvar {word} = 1\ndevice d\nchannel 1\n}}");
        let expected: String = format!("var {word} = 1\ndevice d\n")
            .chars()
            .take(POSITION_CHARS)
            .collect();
        assert_eq!(trace(&source), [format!("Error @{expected:?}")], "{word}");
    }
}

/// 予約していない語は、キーワードと同じ綴りでも変数名にできる。
/// Non-reserved words can name a variable even when spelled like a keyword.
#[test]
fn non_reserved_words_are_accepted_as_variable_names() {
    for word in [
        "up", "down", "updown", "random", "major", "true", "false", "devices", "Device",
    ] {
        assert!(
            matches!(
                parse_source(&format!("var {word} = 1")).as_ref().map(|(_, b)| b.as_slice()),
                Ok([Block::Var(v)]) if v.name == word && v.value == "1"
            ),
            "{word}"
        );
    }
}
