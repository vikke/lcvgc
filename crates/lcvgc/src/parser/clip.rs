use nom::{bytes::complete::tag, character::complete::char, combinator::opt, IResult};

use crate::ast::clip::*;
use crate::ast::clip_drum::DrumClipKeyword;
use crate::ast::doc::{ExampleRender, SyntaxDoc};
use crate::ast::TopLevelKeyword;
use crate::parser::cell_normalize::{expand_bar_jump_cells, expand_pipe_cells, CellToken};
use crate::parser::clip_arpeggio::{parse_arpeggio, starts_with_arp_keyword};
use crate::parser::clip_bar_jump::parse_bar_jump;
use crate::parser::clip_cc::{parse_cc_step, parse_cc_target, parse_cc_time};
use crate::parser::clip_drum::{
    expand_repetition, tokenize_drum_pattern, tokenize_probability_pattern,
};
use crate::parser::clip_note::parse_note_event;
use crate::parser::clip_options::parse_clip_options;
use crate::parser::clip_repetition::parse_repetition;
use crate::parser::common::{identifier, parse_note_value, parse_u16, relocate_failure, ws, ws1};

/// clip 本体がドラム clip かどうかを先読みで判定する。
///
/// `use` の直後が半角空白のときだけドラム clip とみなす（タブや改行は不可）。
///
/// Peeks whether a clip body is a drum clip.
///
/// Only `use` directly followed by an ASCII space counts; a tab or a newline does not.
///
/// # Arguments
/// * `input` - `{` より後の入力 / Input after `{`
///
/// # Returns
/// ドラム clip なら `true` / `true` for a drum clip
fn is_drum_body(input: &str) -> bool {
    input
        .trim_start()
        .strip_prefix(DrumClipKeyword::Use.keyword())
        .is_some_and(|rest| rest.starts_with(' '))
}

/// `clip NAME [options] { body }` ブロックをパースする。
///
/// Parse a `clip NAME [options] { body }` block.
pub fn parse_clip(input: &str) -> IResult<&str, ClipDef> {
    let (input, _) = ws(input)?;
    let (input, _) = tag(TopLevelKeyword::Clip.keyword())(input)?;
    let (input, _) = ws1(input)?;
    let (input, name) = identifier(input)?;
    let (input, _) = ws(input)?;
    let (input, options) = parse_clip_options(input)?;
    let (input, _) = ws(input)?;
    let (input, _) = char('{')(input)?;
    let (input, _) = ws(input)?;

    // ドラムクリップかどうかを先読みで判定（"use"キーワードで始まるか）
    // Peek to determine if this is a drum clip (starts with "use" keyword)
    if is_drum_body(input) {
        let (input, body) = parse_drum_body(input)?;
        let (input, _) = ws(input)?;
        let (input, _) = char('}')(input)?;
        Ok((
            input,
            ClipDef {
                name: name.to_string(),
                options,
                body: ClipBody::Drum(body),
            },
        ))
    } else {
        let (input, body) = parse_pitched_body(input)?;
        let (input, _) = ws(input)?;
        let (input, _) = char('}')(input)?;
        Ok((
            input,
            ClipDef {
                name: name.to_string(),
                options,
                body: ClipBody::Pitched(body),
            },
        ))
    }
}

/// Parse the body of a pitched clip.
fn parse_pitched_body(mut input: &str) -> IResult<&str, PitchedClipBody> {
    let mut lines: Vec<PitchedLine> = Vec::new();
    let mut cc_automations = Vec::new();
    // 直前に `---` セパレータがあったかどうか。
    // `true` のとき、次に作成される PitchedLine は強制的に新レイヤー
    // (`is_layer_start = true`) として扱う。
    //
    // Whether the previous token was a `---` divider. When `true`, the next
    // line forced into a new layer regardless of instrument continuity.
    let mut force_layer_start = false;

    loop {
        let (rest, _) = ws(input)?;
        input = rest;

        // 閉じ波括弧の確認
        // Check for closing brace
        if input.starts_with('}') {
            break;
        }

        // `---` レイヤー分離行 (ハイフン3文字、前後空白可、独立行) を消費する。
        // 次に作成される PitchedLine は新レイヤー扱いになる。
        //
        // Consume a `---` divider line. The next PitchedLine becomes a fresh layer.
        if let Some(rest) = consume_dash_divider(input) {
            force_layer_start = true;
            input = rest;
            continue;
        }

        // CCオートメーションを試行（instrument.paramパターン）
        // Try CC automation (instrument.param pattern)
        if let Ok((_, _target)) = parse_cc_target(input) {
            // CC行 - まずタイム形式、次にステップ形式を試行
            // （タイム形式は value@bar.beat を要求するためステップ形式に誤マッチしない。
            //  ステップ形式は parse_u8 で値だけ部分マッチしてしまうため先に試行すると
            //  タイム形式の入力を誤消費する）
            // It's a CC line - try time first, then step
            // (Time format requires value@bar.beat so it won't false-match step format.
            //  Step format can partially match just the value via parse_u8,
            //  incorrectly consuming time-format input if tried first)
            if let Ok((rest, cc)) = parse_cc_time(input) {
                cc_automations.push(cc);
                input = rest;
                continue;
            }
            if let Ok((rest, cc)) = parse_cc_step(input) {
                cc_automations.push(cc);
                input = rest;
                continue;
            }
        }

        // 楽器名をパース
        // Parse instrument name
        let (rest, inst_name) = identifier(input)?;
        let (rest, _) = ws1(rest)?;

        // 要素をパース
        // Parse elements
        let mut elements = Vec::new();
        let mut current = rest;

        loop {
            let (r, _) = ws(current)?;
            current = r;

            if current.starts_with('}') || current.is_empty() {
                break;
            }

            // 同一または別の楽器、 `resolution` キーワード、 CC 行による改行を確認
            // (この行の終端)。
            // 別の楽器行 (例: `lead c:5:4` の次行 `bass c:3:4`) の判定は、
            // 次の identifier がそれ単独では note としてパースできない (= note 表記
            // でない) ことで行う。 単音 `c d eb` などは parse_note_event で識別子
            // として消費される側で、 ここでは「楽器名らしき長めの識別子」を
            // 検出して新行に切り替える。
            //
            // Detect end-of-line by peeking the next identifier.
            //   - same instrument name → break (existing behavior)
            //   - `resolution` keyword → break (existing behavior)
            //   - identifier followed by `.` → CC line, break (existing behavior)
            //   - identifier that does NOT parse as a note token → another
            //     instrument line, break (new behavior)
            if let Ok((_, next_ident)) = identifier(current) {
                if next_ident == inst_name || next_ident == DrumClipKeyword::Resolution.keyword() {
                    break;
                }
                let after_ident = &current[next_ident.len()..];
                if after_ident.starts_with('.') {
                    break;
                }
                // 識別子が note としてパース可能 (`c:3:8`, `eb`, `cm7:4:1` 等) なら
                // この line 内の要素として続行。 そうでなければ別楽器の新行とみなす。
                // 注意: `parse_note_event` は `bass` のような楽器名でも先頭の `b`
                // のみを音名として消費して成功してしまう。 そのため、
                // パース後の残り文字が「ノート要素として完結」したことも確認する
                // 必要がある。 楽器名と note の境界は、 note の直後が空白 / 改行 /
                // `}` / EOF / アーティキュレーション (`'` `g`) / アルペジオ (`(`) /
                // 付点 (`.`) のいずれかであることで判別する。
                //
                // The identifier may be a partial note prefix of an instrument
                // name (e.g. `bass` parses as note `b` with leftover `ass`).
                // Treat the token as a real note only when the parser leaves
                // a clean separator after it.
                let note_token_ok = match parse_note_event(current) {
                    Ok((after, _)) => {
                        let next_ch = after.chars().next();
                        // ノート直後に許容するセパレータ:
                        //   - 空白系 / `}` / EOF / staccato `'` / アルペジオ開始 `(` / 付点 `.`
                        //   - サフィックス `gN` / `vN` (直後が数字であることを要求)
                        // Velocity suffix `vN` is treated like the gate suffix `gN`.
                        matches!(
                            next_ch,
                            None | Some(' ' | '\t' | '\r' | '\n' | '}' | '\'' | '(' | '.')
                        ) || (after.starts_with('g') || after.starts_with('v'))
                            && after.chars().nth(1).is_some_and(|c| c.is_ascii_digit())
                    }
                    // 使えない音価は楽器名ではなく音符の誤りなので、行を終えずに報告する。
                    // An invalid note value is a mistake in a note, not an instrument name.
                    Err(e @ nom::Err::Failure(_)) => return Err(e),
                    Err(_) => false,
                };
                if !note_token_ok {
                    break;
                }
            }

            // 単一のピッチド要素をパース（繰り返しグループの中身と共通の処理）。
            // Parse a single pitched element (shared with repetition-group content).
            match parse_one_pitched_element(current)? {
                (r, Some(el)) => {
                    elements.push(el);
                    current = r;
                }
                // 他にパースできるものがないため終了
                // Can't parse anything else, break
                (_, None) => break,
            }
        }

        if !elements.is_empty() {
            // is_layer_start を判定する:
            //   - 直前に `---` があれば強制 true
            //   - 最初のラインなら true
            //   - 直前のラインと instrument が異なれば true
            //   - それ以外 (同 instrument の連続) は false → 連結
            //
            // Determine is_layer_start:
            //   - forced true if a `---` divider preceded this line
            //   - true for the first line in the body
            //   - true when the instrument differs from the previous line
            //   - otherwise false (consecutive same-instrument line → merged)
            let is_layer_start = force_layer_start
                || lines
                    .last()
                    .map(|prev| prev.instrument != inst_name)
                    .unwrap_or(true);
            lines.push(PitchedLine {
                instrument: inst_name.to_string(),
                elements,
                is_layer_start,
            });
            force_layer_start = false;
        }

        input = current;
    }

    Ok((
        input,
        PitchedClipBody {
            lines,
            cc_automations,
        },
    ))
}

/// `---` レイヤー分離行を消費する。
///
/// 入力先頭がちょうど 3 文字のハイフン (`---`) で始まり、その後ろが
/// 空白のみで改行 / EOF / `}` に到達する場合のみマッチし、消費後の残り入力を返す。
/// マッチしなければ `None`。
///
/// 仕様:
///   - ハイフンは厳密に 3 文字 (`----` のような 4 文字以上はマッチしない)
///   - 前後の空白 (タブ含む) は許容
///   - 行末は `\n` `\r\n` `\r` または EOF / `}` (clip body 終端)
///
/// Consume a `---` layer divider line. Matches only when the input starts
/// with exactly three hyphens, optionally surrounded by horizontal whitespace,
/// and terminated by a newline / EOF / closing brace. Returns the remaining
/// input if matched, or `None` otherwise.
pub(crate) fn consume_dash_divider(input: &str) -> Option<&str> {
    // 行頭の水平方向空白をスキップ
    // Skip leading horizontal whitespace
    let trimmed = input.trim_start_matches([' ', '\t']);
    let after_dashes = trimmed.strip_prefix("---")?;
    // 直後に追加のハイフンが続く場合 (`----` 等) はセパレータとして扱わない
    // Reject 4+ hyphens
    if after_dashes.starts_with('-') {
        return None;
    }
    // ハイフン後の水平方向空白をスキップ
    // Skip trailing horizontal whitespace
    let after_ws = after_dashes.trim_start_matches([' ', '\t']);
    // 行末確認: 改行 / EOF / `}` (clip body の終端)
    // Verify line end
    if let Some(rest) = after_ws.strip_prefix("\r\n") {
        Some(rest)
    } else if let Some(rest) = after_ws.strip_prefix('\n') {
        Some(rest)
    } else if let Some(rest) = after_ws.strip_prefix('\r') {
        Some(rest)
    } else if after_ws.is_empty() || after_ws.starts_with('}') {
        Some(after_ws)
    } else {
        None
    }
}

/// 角括弧の和音 `[音名 音名 ...]:音価` をパースする。
///
/// Parse a chord bracket: `[note1 note2 ...]:dur`
///
/// # Errors
/// 音価が 0 または大きすぎる場合は、`[` を指す `nom::Err::Failure`
/// `nom::Err::Failure` at `[` when the note value is 0 or too large
fn parse_chord_bracket(input: &str) -> IResult<&str, PitchedElement> {
    let chord_start = input;
    let (input, _) = char('[')(input)?;
    let mut notes = Vec::new();
    let mut current = input;

    loop {
        let (r, _) = ws(current)?;
        current = r;
        if current.starts_with(']') {
            current = &current[1..];
            break;
        }
        // 音名とオプションのオクターブをパース
        // Parse note_name and optional octave
        let (r, name) = crate::parser::common::note_name(current)?;
        let (r, oct) = opt(|i| {
            let (i, _) = char(':')(i)?;
            crate::parser::common::parse_u8(i)
        })(r)?;
        notes.push((name, oct));
        current = r;
    }

    // :duration をパース
    // Parse :duration
    let (current, dur) = if current.starts_with(':') {
        let (r, _) = char(':')(current)?;
        let (r, d) = parse_note_value(r).map_err(|e| relocate_failure(e, chord_start))?;
        (r, Some(d))
    } else {
        (current, None)
    };

    let (current, dotted) = opt(tag("."))(current)?;
    let (current, suffix) = crate::parser::clip_articulation::parse_note_suffix(current)?;
    let art = suffix.articulation;
    let vel = suffix.velocity;

    // アルペジオを確認
    // Check for arpeggio
    let (current, _) = ws(current)?;
    let (current, arp) = parse_arpeggio(current)?;

    Ok((
        current,
        PitchedElement::ChordBracket {
            notes,
            duration: dur,
            dotted: dotted.is_some(),
            articulation: art,
            arpeggio: arp,
            velocity: vel,
        },
    ))
}

/// Drum row の論理 1 行を読み出す。
///
/// 行末が `\` (バックスラッシュ) + 改行のとき、次行を同 row の続きとして
/// 連結する。`\` の後は行末まで空白のみを許容する。継続行先頭の空白は
/// trim され、前の論理行の末尾とは半角スペース 1 個でつなぐ。
///
/// Reads a single *logical* drum-row line, joining backslash-continued
/// physical lines. The trailing `\` plus optional whitespace and the newline
/// are stripped; leading whitespace on the continuation is trimmed; the
/// joined fragment is appended with a single space separator so the
/// downstream tokenizer treats them as a single pattern string.
///
/// # Returns
/// `(logical_line, rest)`:
/// - `logical_line` ... 連結後のパターン文字列 (改行を含まない)
/// - `rest`         ... 末尾の `\n` を消費した残りの input
fn read_logical_drum_line(input: &str) -> (String, &str) {
    let mut acc = String::new();
    let mut cursor = input;
    loop {
        let line_end = cursor.find('\n').unwrap_or(cursor.len());
        let line = &cursor[..line_end];

        // 行末の `\` 継続マーカーを検出する。`\` の後ろは空白のみを許容。
        // Detect a `\` continuation marker at end-of-line (trailing whitespace ok).
        let trimmed_end = line.trim_end();
        let has_continuation = trimmed_end.ends_with('\\');

        if has_continuation {
            // `\` を除いた本文を追加
            let body = &trimmed_end[..trimmed_end.len() - 1];
            if !acc.is_empty() {
                acc.push(' ');
            }
            acc.push_str(body.trim_start());

            if line_end == cursor.len() {
                // EOF: `\` で終わったが次行がない → そのまま終了
                cursor = &cursor[line_end..];
                break;
            }
            // 改行を消費して次の物理行へ
            cursor = &cursor[line_end + 1..];
            continue;
        }

        if !acc.is_empty() {
            acc.push(' ');
            acc.push_str(line.trim());
        } else {
            acc.push_str(line);
        }
        // 末尾の改行も消費 (なければ EOF)
        cursor = if line_end == cursor.len() {
            &cursor[line_end..]
        } else {
            &cursor[line_end + 1..]
        };
        break;
    }
    (acc, cursor)
}

/// ドラム clip の本体をパースする。
///
/// Parse the body of a drum clip.
fn parse_drum_body(input: &str) -> IResult<&str, DrumClipBody> {
    let (input, _) = ws(input)?;
    let (input, _) = tag(DrumClipKeyword::Use.keyword())(input)?;
    let (input, _) = ws1(input)?;
    let (input, kit) = identifier(input)?;
    let (input, _) = ws(input)?;
    let (input, _) = tag(DrumClipKeyword::Resolution.keyword())(input)?;
    let (input, _) = ws1(input)?;
    let resolution_start = input;
    let (input, resolution) = parse_u16(input)?;

    // resolution < 4 だと beats_per_step = resolution/4 = 0 となり、
    // 下流の `expand_pipe_cells` の `assert!(beats_per_step > 0)` で panic する。
    // ここで構文エラー (nom Failure) として弾き、panic を未然に防ぐ。
    // 4/4 拍子では 1 小節 = 4 拍なので、各拍に最低 1 セル割り当てるには
    // resolution が 4 以上である必要がある。
    //
    // resolution < 4 would make beats_per_step (= resolution/4) == 0, which
    // panics downstream in `expand_pipe_cells`. Reject it here as a parse error.
    if resolution < 4 {
        return Err(nom::Err::Failure(nom::error::Error::new(
            resolution_start,
            nom::error::ErrorKind::Verify,
        )));
    }

    // 4/4拍子用
    // for 4/4 time
    let beats_per_step = resolution as usize / 4;

    let mut rows: Vec<crate::ast::clip_drum::DrumRow> = Vec::new();
    let mut cc_automations = Vec::new();
    let mut current = input;

    loop {
        let (r, _) = ws(current)?;
        current = r;

        if current.starts_with('}') || current.is_empty() {
            break;
        }

        // `---` レイヤー分離行を消費する (drum body では現状 no-op、将来拡張用に予約)。
        // Consume `---` divider (no-op in drum body; reserved for future layer support).
        if let Some(rest) = consume_dash_divider(current) {
            current = rest;
            continue;
        }

        // CCオートメーションを試行（タイム形式を先に試行）
        // Try CC automation (try time format first)
        if let Ok((_, _target)) = parse_cc_target(current) {
            if let Ok((r, cc)) = parse_cc_time(current) {
                cc_automations.push(cc);
                current = r;
                continue;
            }
            if let Ok((r, cc)) = parse_cc_step(current) {
                cc_automations.push(cc);
                current = r;
                continue;
            }
        }

        // 楽器名のパースを試行。失敗した場合は確率行の可能性がある
        // Try to parse instrument name. If it fails, this may be a probability row
        if let Ok((r, inst_name)) = identifier(current) {
            let (r, _) = ws(r)?;

            // 行末までパターンを読み取る (行末 `\` で次行に継続)
            // Read the pattern until end of line (backslash-continued lines join)
            let (pattern_owned, after_line) = read_logical_drum_line(r);
            let pattern = pattern_owned.trim();

            if pattern.is_empty() {
                current = after_line;
                continue;
            }

            // 確率行かどうかを確認（すべての文字が0-9、`.`、`|`、`>`、`(`、`)`、`*`、スペース）
            // Check if this could be a probability row (all chars are 0-9, `.`, `|`, `>`,
            // `(`, `)`, `*`, space)
            let is_prob = pattern.chars().all(|c| {
                c.is_ascii_digit() || matches!(c, '.' | '|' | '>' | '(' | ')' | '*' | ' ')
            });

            if is_prob && !rows.is_empty() {
                // 直前のドラム行に対する確率行 — `(...)*N` 展開 → トークナイズ →
                // `|` 解決 → `>N` 解決 → flat な確率値列
                // Probability row for the previous drum row.
                let prob = build_probability_row(pattern, beats_per_step, resolution as usize)
                    .map_err(|_| {
                        nom::Err::Failure(nom::error::Error::new(
                            current,
                            nom::error::ErrorKind::Char,
                        ))
                    })?;
                if let Some(last) = rows.last_mut() {
                    // 確率行を直前ヒット行の長さへ循環タイルで揃える。
                    // Tile the probability row to the paired hit row's length.
                    last.probability = Some(tile_probability_to_len(&prob, last.hits.len()));
                }
            } else {
                // ヒットパターン行 — `(...)*N` 展開 → トークナイズ → `|` 解決 →
                // `>N` 解決 → flat な HitSymbol 列
                // Hit pattern row.
                let hits = build_drum_hits(pattern, beats_per_step, resolution as usize).map_err(
                    |_| {
                        nom::Err::Failure(nom::error::Error::new(
                            current,
                            nom::error::ErrorKind::Char,
                        ))
                    },
                )?;
                rows.push(crate::ast::clip_drum::DrumRow {
                    instrument: inst_name.to_string(),
                    hits,
                    probability: None,
                });
            }

            current = after_line;
        } else {
            // 楽器名がない行 — 確率行としてパース
            // Line without instrument name — parse as probability row
            let (pattern_owned, after_line) = read_logical_drum_line(current);
            let pattern = pattern_owned.trim();

            if pattern.is_empty() {
                current = after_line;
                continue;
            }

            // 確率行かどうかを確認（すべての文字が0-9、`.`、`|`、`>`、`(`、`)`、`*`、スペース）
            // Check if all chars are probability-compatible.
            let is_prob = pattern.chars().all(|c| {
                c.is_ascii_digit() || matches!(c, '.' | '|' | '>' | '(' | ')' | '*' | ' ')
            });

            if is_prob && !rows.is_empty() {
                // パイプ・小節ジャンプ含めて新パイプラインで解決
                // Resolve via the new cell-token pipeline (incl. `|` / `>N`).
                let prob = build_probability_row(pattern, beats_per_step, resolution as usize)
                    .map_err(|_| {
                        nom::Err::Failure(nom::error::Error::new(
                            current,
                            nom::error::ErrorKind::Char,
                        ))
                    })?;
                if let Some(last) = rows.last_mut() {
                    // 確率行を直前ヒット行の長さへ循環タイルで揃える。
                    // Tile the probability row to the paired hit row's length.
                    last.probability = Some(tile_probability_to_len(&prob, last.hits.len()));
                }
            } else {
                return Err(nom::Err::Failure(nom::error::Error::new(
                    current,
                    nom::error::ErrorKind::Char,
                )));
            }

            current = after_line;
        }
    }

    Ok((
        current,
        DrumClipBody {
            kit: kit.to_string(),
            resolution,
            rows,
            cc_automations,
        },
    ))
}

/// ドラム行 (string) を新パイプラインで `Vec<HitSymbol>` まで解決する。
///
/// パイプライン:
///   1. `expand_repetition` で `(...)*N` を string 段で展開する。
///   2. `tokenize_drum_pattern` で `CellToken<HitSymbol>` 列に変換する。
///   3. `expand_pipe_cells` で `|` を拍境界スナップに変換する (skip = `Rest`)。
///   4. `expand_bar_jump_cells` で `>N` を絶対位置スナップに変換する。
///      `steps_per_bar` は `resolution` を 1 小節分のセル数として使う。
///      長さの padding/truncate は呼び出し側 (= シーケンサ) に任せるため、
///      `total_steps = None` を指定する。
///
/// Resolve a drum row string into a flat `Vec<HitSymbol>` via the new
/// cell-token pipeline.
///
/// # Arguments
/// * `pattern` - ドラム行の生文字列 / raw drum row text
/// * `beats_per_step` - 1 拍あたりのセル数 / cells per beat
/// * `steps_per_bar` - 1 小節あたりのセル数 (= resolution) / cells per bar
///
/// # Returns
/// `Ok(Vec<HitSymbol>)` — 展開済みのヒット列 / expanded hit sequence
///
/// # Errors
/// 未知のシンボル文字、`>` の後ろの数字欠落、`BarJump(0)` などでエラーを返す。
/// Returns an error on unknown symbols, `>` without digits, or `BarJump(0)`.
fn build_drum_hits(
    pattern: &str,
    beats_per_step: usize,
    steps_per_bar: usize,
) -> Result<Vec<crate::ast::clip_drum::HitSymbol>, String> {
    let after_rep = expand_repetition(pattern);
    let tokens = tokenize_drum_pattern(&after_rep)?;
    let piped = expand_pipe_cells(
        &tokens,
        beats_per_step,
        &crate::ast::clip_drum::HitSymbol::Rest,
    );
    let flat = expand_bar_jump_cells(
        &piped,
        steps_per_bar,
        None,
        &crate::ast::clip_drum::HitSymbol::Rest,
    )?;
    Ok(flat)
}

/// 確率行 (string) を新パイプラインで `Vec<u8>` まで解決する。
///
/// `tokenize_probability_pattern` を使う以外は `build_drum_hits` と同じ流れ。
/// `expand_pipe_cells` / `expand_bar_jump_cells` の `skip_cell` には
/// 確率行の意味で「常に発音」を表す 100 を渡す (= drum 行 `Rest` に相当)。
///
/// `>N` (小節ジャンプ) を含む場合のみ `expand_bar_jump_cells` で絶対位置
/// スナップ + 小節境界への切り上げを行う。含まない場合は、確率行が勝手に
/// 1 小節長へ膨らむのを避けるため切り上げを行わず、生のセル長のまま返す。
/// これにより `..1.` (4 セル) のような短い確率行が、呼び出し側で
/// [`tile_probability_to_len`] によりヒット行長へ正しく循環タイルされる。
///
/// Resolve a probability row string into a flat `Vec<u8>` via the new
/// cell-token pipeline. When the row contains no `>N` bar jump, the
/// bar-boundary round-up step is skipped so the row keeps its raw cell
/// length (letting the caller tile it to the hit row length).
///
/// # Arguments
/// * `pattern` - 確率行の生文字列 / raw probability row text
/// * `beats_per_step` - 1 拍あたりのセル数 / cells per beat
/// * `steps_per_bar` - 1 小節あたりのセル数 (= resolution) / cells per bar
///
/// # Returns
/// `Ok(Vec<u8>)` — 展開済みの確率値列 / expanded probability sequence
///
/// # Errors
/// 未知のシンボル、`>N` 不正でエラーを返す。
/// Returns an error on unknown symbols or invalid `>N`.
fn build_probability_row(
    pattern: &str,
    beats_per_step: usize,
    steps_per_bar: usize,
) -> Result<Vec<u8>, String> {
    let after_rep = expand_repetition(pattern);
    let tokens: Vec<CellToken<u8>> = tokenize_probability_pattern(&after_rep)?;
    // 確率行の `skip_cell` は「ステップなし = 常に発音 (100)」。
    // これは drum 行で `.` = Rest と扱うのと同じ「埋め役」。
    let piped = expand_pipe_cells(&tokens, beats_per_step, &100u8);
    // `>N` を含まなければ小節切り上げをスキップし、生長を保持する。
    // `>N` を含む場合のみ絶対位置スナップ (小節境界切り上げ込み) を行う。
    let has_bar_jump = piped.iter().any(|t| matches!(t, CellToken::BarJump(_)));
    if !has_bar_jump {
        let flat: Vec<u8> = piped
            .into_iter()
            .filter_map(|t| match t {
                CellToken::Cell(v) => Some(v),
                _ => None,
            })
            .collect();
        return Ok(flat);
    }
    let flat = expand_bar_jump_cells(&piped, steps_per_bar, None, &100u8)?;
    Ok(flat)
}

/// 確率行を、紐づくヒット行の長さ (`target_len`) まで循環 (タイル) で揃える。
///
/// 確率行はヒット行と 1 対 1 で位置対応する。確率行が短い場合、コンパイラ側は
/// 範囲外を「抽選なし = 100% 発音」として扱うため、`(x.x.) * 8` (32 セル) に対し
/// `..1.` (4 セル) のように短い確率行を書くと 5 セル目以降が全て鳴ってしまう。
/// これを避けるため、確率行を `prob[i % prob.len()]` で `target_len` まで繰り返し、
/// `(..1.) * 8` と書いたのと同じ結果にする。
///
/// 長さの揃え方:
///   - `prob.len() < target_len` : 循環 (タイル) で埋める
///   - `prob.len() == target_len`: そのまま (値は変化しない)
///   - `prob.len() > target_len` : `target_len` へ切り詰める
///   - `prob.is_empty()`         : 循環元が無いので 100 (常に発音) で埋める
///
/// # Arguments
/// * `prob` - 確率行の flat な確率値列 (0-100) / Flat probability values.
/// * `target_len` - 紐づくヒット行のセル数 / Cell count of the paired hit row.
///
/// # Returns
/// `target_len` 長に揃えた確率値列 / Probability values resized to `target_len`.
fn tile_probability_to_len(prob: &[u8], target_len: usize) -> Vec<u8> {
    if prob.is_empty() {
        // 循環元が無い場合は「常に発音 (100)」で埋め、ゼロ除算を避ける。
        // No source to tile from: fill with 100 (always fire) and avoid div-by-zero.
        return vec![100u8; target_len];
    }
    (0..target_len).map(|i| prob[i % prob.len()]).collect()
}

/// 単一のピッチド要素を1つだけパースする。
///
/// クリップ本体 (`parse_pitched_body`) と繰り返しグループの中身
/// (`parse_repetition_content`) の双方から共有する。要素パースを二重実装すると、
/// 片方にだけ機能（例: `arp(...)`）が実装されて取りこぼす不具合
/// （繰り返しグループ `(...)*N` の中で arpeggio が失われる等）が起きるため、
/// 単一の関数に集約して両者の挙動が乖離しないようにする。
///
/// `(...)` のネストは `Repetition` ノードとして保持され、後段（コンパイル時）で
/// 再帰的に再パース・展開されるため、`((処理))` のような入れ子は内側から評価される。
///
/// 戻り値:
/// - `Ok((rest, Some(element)))`: 要素を1つパースできた。
/// - `Ok((input, None))`: ここではどの要素にもマッチしなかった（呼び出し側はループ終了）。
/// - `Err(..)`: パース途中での致命的エラー。
///
/// Parse exactly one pitched element. Shared by both the clip body parser
/// (`parse_pitched_body`) and the repetition-group content parser
/// (`parse_repetition_content`) so element handling (notes, chords, arpeggios,
/// bar jumps, nested repetitions, pipe snaps) never diverges between the two.
/// Nested `(...)` is kept as a `Repetition` node and re-parsed/expanded
/// recursively at compile time, so `((...))` evaluates inside-out.
/// `Ok((_, None))` means "nothing matched here".
fn parse_one_pitched_element(input: &str) -> IResult<&str, Option<PitchedElement>> {
    // `|` 拍境界スナップ（単独トークン = 次が空白/改行/EOF/} のみ受理）。
    // `|` beat-boundary snap (standalone token only).
    if let Some(after) = input.strip_prefix('|') {
        let next_ch = after.chars().next();
        if matches!(next_ch, None | Some(' ' | '\t' | '\r' | '\n' | '}')) {
            return Ok((after, Some(PitchedElement::PipeSnap)));
        }
    }

    // 小節ジャンプ / Bar jump
    if let Ok((r, bj)) = parse_bar_jump(input) {
        return Ok((r, Some(PitchedElement::BarJump(bj))));
    }

    // リピート（ネスト対応。中身は後段で再帰的に再パースされる）
    // Repetition (nesting supported; content is re-parsed recursively later)
    if let Ok((r, rep)) = parse_repetition(input) {
        validate_repetition_content(input, rep.content.len())?;
        return Ok((r, Some(PitchedElement::Repetition(rep))));
    }

    // コード括弧 [notes]:dur arp(...) / Chord bracket
    if input.starts_with('[') {
        let (r, chord) = parse_chord_bracket(input)?;
        return Ok((r, Some(chord)));
    }

    // 和音に続かない `arp` を音名 `a` として読まない。
    // Do not read an `arp` that follows no chord as the note `a`.
    if starts_with_arp_keyword(input) {
        return Err(nom::Err::Failure(nom::error::Error::new(
            input,
            nom::error::ErrorKind::Verify,
        )));
    }

    // ノートイベント（単音またはコード名）+ サフィックス + arp
    // Note event (single note or chord name) + suffix + arpeggio
    // 音符でない場合 (`Error`) だけ「要素なし」とし、使えない音価 (`Failure`) は伝える。
    // Only a non-note (`Error`) means "no element"; an invalid note value propagates.
    let note_event = match parse_note_event(input) {
        Err(e @ nom::Err::Failure(_)) => return Err(e),
        result => result.ok(),
    };
    if let Some((r, note)) = note_event {
        let (r, suffix) = crate::parser::clip_articulation::parse_note_suffix(r)?;
        let art = suffix.articulation;
        let vel = suffix.velocity;
        // コード名に続く `arp(...)` を ChordName.arpeggio に格納する。
        // 単音 (`Single`) や休符 (`Rest`) には arp は付かない（構文のみ消費）。
        //
        // Attach a trailing `arp(...)` to ChordName. Single notes and rests
        // cannot carry an arpeggio; the parser just consumes the syntax.
        let (r, _) = ws(r)?;
        if let (r2, Some(arp)) = parse_arpeggio(r)? {
            let note_with_arp = match note {
                crate::ast::clip_note::NoteEvent::ChordName {
                    root,
                    suffix,
                    octave,
                    duration,
                    dotted,
                    arpeggio: _,
                } => crate::ast::clip_note::NoteEvent::ChordName {
                    root,
                    suffix,
                    octave,
                    duration,
                    dotted,
                    arpeggio: Some(arp),
                },
                other => other,
            };
            return Ok((r2, Some(PitchedElement::Note(note_with_arp, art, vel))));
        }
        return Ok((r, Some(PitchedElement::Note(note, art, vel))));
    }

    // どの要素にもマッチしない / Nothing matched
    Ok((input, None))
}

/// 繰り返しの中身を検証する。
///
/// 中身は文字列のまま保持され、展開時に改めてパースされる。検証しないと、旧記法の
/// `arp(up, 16)` のような誤りが再生するまで分からない。
///
/// Validate the content of a repetition. The content is kept as text and parsed
/// again on expansion, so without this check a mistake such as the old
/// `arp(up, 16)` would stay hidden until playback.
///
/// # Arguments
/// * `input` - `(` から始まる入力 / Input starting at `(`
/// * `content_len` - 括弧の中身のバイト長 / Byte length of the content in parentheses
///
/// # Errors
/// 中身に誤りがある場合、`input` の中でその位置を指す `nom::Err::Failure`
/// `nom::Err::Failure` pointing at the mistake within `input`
fn validate_repetition_content(
    input: &str,
    content_len: usize,
) -> Result<(), nom::Err<nom::error::Error<&str>>> {
    let content_end = 1 + content_len;
    // 失敗位置は入力の残りの長さから求められるため、`)` より後ろも含めた残りに直す。
    // Failure positions are derived from the remaining length, so extend the
    // remainder past `)` to the end of the input.
    parse_pitched_elements(&input[1..content_end])
        .map(|_| ())
        .map_err(|e| {
            e.map(|e| nom::error::Error::new(&input[content_end - e.input.len()..], e.code))
        })
        .map_err(|e| match e {
            nom::Err::Error(e) => nom::Err::Failure(e),
            other => other,
        })
}

/// 読めるところまでピッチド要素を並べて読む。
/// Parse pitched elements for as long as they match.
fn parse_pitched_elements(
    content: &str,
) -> Result<Vec<PitchedElement>, nom::Err<nom::error::Error<&str>>> {
    let mut elements = Vec::new();
    let mut current = content;
    loop {
        (current, _) = ws(current)?;
        if current.is_empty() {
            break;
        }
        let (rest, Some(element)) = parse_one_pitched_element(current)? else {
            break;
        };
        elements.push(element);
        current = rest;
    }
    Ok(elements)
}

/// 繰り返し content 文字列をピッチド要素列にパースする。
/// Repetition の content（括弧の中身）を PitchedElement のリストに変換する。
///
/// 本体パーサーと同じ `parse_one_pitched_element` を用いるため、arpeggio や
/// ネストした繰り返しなど全要素を本体と同等に扱える。
///
/// Parse repetition content string into a vector of pitched elements.
/// Uses the same `parse_one_pitched_element` as the clip body, so arpeggios,
/// nested repetitions, and all other elements are handled identically.
pub fn parse_repetition_content(content: &str) -> Result<Vec<PitchedElement>, String> {
    parse_pitched_elements(content).map_err(|e| format!("{:?}", e))
}

/// この構文の説明と例文（文法チュートリアルの素材。`lsp::tutorial` が集める）
/// Syntax docs for this parser (tutorial material collected by `lsp::tutorial`).
pub const DOCS: &[SyntaxDoc] = &[
    SyntaxDoc {
        id: "clip",
        title_ja: "clip（音程楽器のフレーズ）",
        title_en: "clip (pitched phrase)",
        desc_ja: &[
            "clip は再生パターンの単位。記法: clip 名前 [オプション] { ... }",
            "音程楽器の行は「楽器名 音符 音符 ...」と並べる",
            "音符は 音名:オクターブ:音価（詳しくは後の節）",
            "同名の clip を再 eval すると 4 小節グリッドの頭で差し替わる",
        ],
        desc_en: &[
            "A clip is a unit of playback. Syntax: clip name [options] { ... }",
            "A pitched line is \"instrument note note ...\"",
            "A note is name:octave:length (details in later sections)",
            "Re-evaluating a clip swaps it in at the next 4-bar grid boundary",
        ],
        example: "clip bass_a [bars 1] {\n\tbass c:3:8 c eb f g::2\n}",
        render: ExampleRender::Live,
        list: None,
    },
    SyntaxDoc {
        id: "clip.multiline",
        title_ja: "複数行と並列レイヤー",
        title_en: "Multiple lines and parallel layers",
        desc_ja: &[
            "同じ楽器名の行が続くと、前の行の続きとして時間順につながる",
            "別の楽器名の行は、clip の頭から同時に鳴る並列レイヤーになる",
            "--- だけの行を挟むと、同じ楽器名でも別レイヤーになる",
        ],
        desc_en: &[
            "Consecutive lines with the same instrument continue in time order",
            "A line with another instrument is a parallel layer from the clip start",
            "A line of just --- starts a new layer even for the same instrument",
        ],
        example: "clip multiline_demo [bars 2] {\n\tbass c:3:4 eb f g\n\tbass ab:3:2 g::2\n\tlead c:5:1\n\t---\n\tlead g:5:1\n}",
        render: ExampleRender::Live,
        list: None,
    },
    SyntaxDoc {
        id: "clip.chord_bracket",
        title_ja: "和音（角括弧）",
        title_en: "Chords (brackets)",
        desc_ja: &[
            "角括弧で囲んだ音を同時に鳴らす。記法: [音名:オクターブ ...]:音価",
            "括弧の中は音名とオクターブだけ。音価は括弧の後ろに書く",
            "オクターブは省略すると直前の値を引き継ぐ",
        ],
        desc_en: &[
            "Notes in brackets sound together. Syntax: [name:octave ...]:length",
            "Inside: note names and octaves only; the length goes after ]",
            "An omitted octave carries over from the previous note",
        ],
        example: "clip chord_bracket_demo [bars 2] {\n\tlead [c:4 eb g bb]:2 [f:3 a c eb]:2\n\tlead [bb:3 d:4 f a]:1\n}",
        render: ExampleRender::Live,
        list: None,
    },
    SyntaxDoc {
        id: "clip.beat_snap",
        title_ja: "| 拍境界スナップ",
        title_en: "| beat snap",
        desc_ja: &[
            "| は次の音を拍の頭にそろえる",
            "1 拍に足りなければ休符で埋め、超えていれば拍の頭まで削る",
        ],
        desc_en: &[
            "| aligns the next note to a beat boundary",
            "Short of a beat it pads with rests; past it, it trims back",
        ],
        example: "clip beat_snap_demo [bars 1] {\n\tbass c:3:8 | d:3:4 | c:3:8 c c c c c | g:3:4\n}",
        render: ExampleRender::Live,
        list: None,
    },
    SyntaxDoc {
        id: "clip.drum",
        title_ja: "ドラム clip",
        title_en: "Drum clip",
        desc_ja: &[
            "先頭で use キット名、resolution 1 文字の音価 を書く",
            "続けて「キットの楽器名 パターン」の行を並べる",
            "行末の \\ で次の行に続けて書ける",
        ],
        desc_en: &[
            "Start with use <kit> and resolution <length per character>",
            "Then write rows of \"kit instrument pattern\"",
            "A trailing \\ continues the row on the next line",
        ],
        example: "clip drums_a [bars 2] {\n\tuse tr808\n\tresolution 16\n\tkick  x...x...x...x... \\\n\t      x...x...x...x.x.\n\tsnare ....x.......x... \\\n\t      ....x.......x...\n\thihat x.x.x.x.x.x.x.x. \\\n\t      x.x.x.x.x.x.x.x.\n}",
        render: ExampleRender::Live,
        list: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::clip_note::NoteEvent;
    use crate::domain::chord::ChordSuffix;
    use crate::domain::pitch::NoteName;

    #[test]
    fn test_simple_pitched_clip() {
        let input = r#"clip bass_a [bars 1] {
  bass c:3:8 c eb f::4 g::2
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        assert_eq!(clip.name, "bass_a");
        assert_eq!(clip.options.bars, Some(1));
        match &clip.body {
            ClipBody::Pitched(body) => {
                assert_eq!(body.lines.len(), 1);
                assert_eq!(body.lines[0].instrument, "bass");
                assert_eq!(body.lines[0].elements.len(), 5);
            }
            _ => panic!("expected pitched"),
        }
    }

    #[test]
    fn test_simple_drum_clip() {
        let input = r#"clip drums_a [bars 1] {
  use tr808
  resolution 16

  bd    x...x...x...x...
  snare ....x.......x...
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        assert_eq!(clip.name, "drums_a");
        match &clip.body {
            ClipBody::Drum(body) => {
                assert_eq!(body.kit, "tr808");
                assert_eq!(body.resolution, 16);
                assert_eq!(body.rows.len(), 2);
                assert_eq!(body.rows[0].instrument, "bd");
                assert_eq!(body.rows[0].hits.len(), 16);
                assert_eq!(body.rows[1].instrument, "snare");
            }
            _ => panic!("expected drum"),
        }
    }

    /// resolution が 4 未満だと beats_per_step = resolution/4 = 0 となり、
    /// 以前は `expand_pipe_cells` の `assert!(beats_per_step > 0)` で panic していた。
    /// パース段階で構文エラー (nom Failure) として弾き、panic させないことを検証する。
    ///
    /// Verifies that resolution < 4 (which makes beats_per_step == 0) is rejected
    /// as a syntax error at parse time instead of panicking downstream.
    #[test]
    fn test_drum_resolution_below_4_is_parse_error_not_panic() {
        for res in [0u16, 1, 2, 3] {
            let input =
                format!("clip d [bars 1] {{\n  use tr808\n  resolution {res}\n  bd x.| x.\n}}");
            // panic せず Err として返ること
            // Returns Err without panicking
            let parsed = std::panic::catch_unwind(|| parse_clip(&input));
            assert!(
                parsed.is_ok(),
                "resolution {res} で panic してはいけない (catch_unwind が捕捉した)"
            );
            assert!(
                parsed.unwrap().is_err(),
                "resolution {res} は構文エラー (nom Err) になるべき"
            );
        }
    }

    /// 小さすぎる resolution の失敗位置は、数字の先頭を指す。
    /// A resolution that is too small fails at the number itself.
    #[test]
    fn small_drum_resolution_fails_at_number() {
        for res in ["0", "3"] {
            let input = format!("clip d {{\n  use tr808\n  resolution {res}\n  bd x.\n}}");
            match parse_clip(&input) {
                Err(nom::Err::Failure(e)) => assert_eq!(e.input, format!("{res}\n  bd x.\n}}")),
                other => panic!("{res}: {other:?}"),
            }
        }
    }

    /// resolution が 4 以上なら従来通りパース成功すること（境界値 4 の確認）。
    /// Verifies resolution == 4 (the minimum valid value) still parses.
    #[test]
    fn test_drum_resolution_4_is_valid() {
        let input = "clip d [bars 1] {\n  use tr808\n  resolution 4\n  bd x.x.\n}";
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Drum(body) => assert_eq!(body.resolution, 4),
            _ => panic!("expected drum"),
        }
    }

    #[test]
    fn test_clip_no_options() {
        let input = r#"clip bass_poly {
  bass c:3:4 eb::4 f::4
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        assert_eq!(clip.name, "bass_poly");
        assert_eq!(clip.options.bars, None);
    }

    #[test]
    fn test_pitched_chord_name() {
        let input = r#"clip chords [bars 4] {
  keys cm7:4:2
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Pitched(body) => {
                assert_eq!(body.lines.len(), 1);
                assert_eq!(body.lines[0].elements.len(), 1);
                match &body.lines[0].elements[0] {
                    PitchedElement::Note(NoteEvent::ChordName { root, suffix, .. }, _, _) => {
                        assert_eq!(*root, NoteName::C);
                        assert_eq!(*suffix, ChordSuffix::Min7);
                    }
                    other => panic!("expected chord name, got {:?}", other),
                }
            }
            _ => panic!("expected pitched"),
        }
    }

    /// `cm arp(random:4)` のような ChordName + arp が、ChordName.arpeggio に
    /// 正しく取り込まれることを検証する。
    /// `cm arp(random:4)` should be parsed with arpeggio attached to ChordName.
    #[test]
    fn test_pitched_chord_name_with_arpeggio() {
        let input = r#"clip arp_clip [bars 1] {
  bass cm arp(random:4)
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Pitched(body) => {
                assert_eq!(body.lines[0].elements.len(), 1);
                match &body.lines[0].elements[0] {
                    PitchedElement::Note(
                        NoteEvent::ChordName {
                            root,
                            suffix,
                            arpeggio,
                            ..
                        },
                        _,
                        _,
                    ) => {
                        assert_eq!(*root, NoteName::C);
                        assert_eq!(*suffix, ChordSuffix::Min);
                        let arp = arpeggio.expect("arpeggio should be Some");
                        assert_eq!(
                            arp.direction,
                            crate::ast::clip_arpeggio::ArpeggioDirection::Random
                        );
                        assert_eq!((arp.step, arp.step_dotted), (4, false));
                    }
                    other => panic!("expected chord name, got {:?}", other),
                }
            }
            _ => panic!("expected pitched"),
        }
    }

    /// 本文の要素を取り出す。
    /// Return the elements of the clip's only line.
    fn first_line_elements(elements: &str) -> Vec<PitchedElement> {
        let input = format!("clip t {{\n  bass {elements}\n}}");
        let (rest, clip) = parse_clip(&input).unwrap();
        assert_eq!(rest, "");
        match clip.body {
            ClipBody::Pitched(body) => body.lines[0].elements.clone(),
            _ => panic!("expected pitched"),
        }
    }

    /// 和音側の付点と arp 側の付点は別々に保持される。
    /// The chord's dot and the step's dot are kept separately.
    #[test]
    fn chord_and_arpeggio_dots_are_independent() {
        for (src, expected) in [
            ("[c:4 e g]:4. arp(up:32)", (true, false)),
            ("[c:4 e g]:4 arp(up:32.)", (false, true)),
        ] {
            match &first_line_elements(src)[..] {
                [PitchedElement::ChordBracket {
                    dotted,
                    arpeggio: Some(arp),
                    ..
                }] => assert_eq!((*dotted, arp.step_dotted), expected),
                other => panic!("{src}: {other:?}"),
            }
        }
    }

    /// arp の後の `a` は音名として読む。単音と休符に付いた arp は読み捨てる。
    /// An `a` after arp is still a note; arp on a note or rest is discarded.
    #[test]
    fn arpeggio_does_not_swallow_following_notes() {
        assert_eq!(first_line_elements("cm7:4:4 arp(up:16) a:3:8 a").len(), 3);
        assert_eq!(
            first_line_elements("c:4 arp(up:16) r:4 arp(up:16) d").len(),
            3
        );
    }

    /// 旧記法と音価の省略は、本文でも繰り返しの中でもエラーになり、`arp` を指す。
    /// The old syntax and a missing step fail at `arp`, in repetitions too.
    #[test]
    fn invalid_arpeggio_fails_at_arp() {
        for (elements, at) in [
            ("cm7:4:4 arp(up, 16) c", "arp(up, 16) c\n}"),
            ("[c:4 e]:4 arp(up)", "arp(up)\n}"),
            ("cm7 arp (up)", "arp (up)\n}"),
            ("(cm7:4:4 arp(up, 16))*2 c", "arp(up, 16))*2 c\n}"),
            ("c ((cm7 arp(up) d)*2 e)*2", "arp(up) d)*2 e)*2\n}"),
            ("(cm7 arp)*2", "arp)*2\n}"),
        ] {
            let input = format!("clip t {{\n  bass {elements}\n}}");
            match parse_clip(&input) {
                Err(nom::Err::Failure(e)) => assert_eq!(e.input, at, "{elements}"),
                other => panic!("{elements}: {other:?}"),
            }
        }
    }

    /// 使えない音価は、本文でも繰り返しの中でもエラーになり、その要素の先頭を指す。
    /// 繰り返しの中身が黙って消えないことも確かめる。
    ///
    /// An invalid note value fails at the start of its element, in repetitions
    /// too, instead of silently dropping the content of the repetition.
    #[test]
    fn invalid_note_value_fails_at_element() {
        for (elements, at) in [
            ("c:3:0", "c:3:0\n}"),
            ("c:3:4 d:3:0 e", "d:3:0 e\n}"),
            ("c:3:4 cm7::0 e", "cm7::0 e\n}"),
            ("c:3:4 r:0 e", "r:0 e\n}"),
            ("c:3:0'", "c:3:0'\n}"),
            ("c:3:0v90g50", "c:3:0v90g50\n}"),
            ("[c e g]:0", "[c e g]:0\n}"),
            ("c [c e g]:0. d", "[c e g]:0. d\n}"),
            ("[c e g]:99999", "[c e g]:99999\n}"),
            ("cm7:4:0 arp(up:16)", "cm7:4:0 arp(up:16)\n}"),
            ("[c e]:0 arp(up:16)", "[c e]:0 arp(up:16)\n}"),
            ("cm7:4:4 arp(up:0)", "arp(up:0)\n}"),
            ("(c:3:0 d)*2", "c:3:0 d)*2\n}"),
            ("(c:3:4 r:0)*2 e", "r:0)*2 e\n}"),
            ("([c e]:0)*2", "[c e]:0)*2\n}"),
            ("((c:3:0)*2)*2", "c:3:0)*2)*2\n}"),
            ("(c:3:4 d:3:99999 e)*2", "d:3:99999 e)*2\n}"),
        ] {
            let input = format!("clip t {{\n  bass {elements}\n}}");
            match parse_clip(&input) {
                Err(nom::Err::Failure(e)) => assert_eq!(e.input, at, "{elements}"),
                other => panic!("{elements}: {other:?}"),
            }
        }
    }

    /// 角括弧の中の 0 と、音価を省いた `:0` はオクターブなので通る。
    /// A 0 inside brackets, or without a note value, is an octave and is accepted.
    #[test]
    fn octave_zero_is_accepted_in_clip() {
        for (elements, count) in [("[c:0 e]:4", 1), ("c:0 cm7:0 c:0:4", 3), ("(c:0 d)*2", 1)] {
            assert_eq!(first_line_elements(elements).len(), count, "{elements}");
        }
    }

    /// 音名で始まる楽器名や CC の行は、これまでどおり新しい行として読む。
    /// Lines starting with a note-like instrument name or a CC target still
    /// begin a new line.
    #[test]
    fn note_like_instrument_names_still_start_new_lines() {
        let input = "clip t {\n  lead c:5:4 d\n  bass c:3:4\n  cello e:3:4 r:4\n  \
                     rhodes cm7:4:4\n  bass.cutoff 0 10\n  ebass f:2:4\n}";
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        let ClipBody::Pitched(body) = &clip.body else {
            panic!("expected pitched");
        };
        let lines: Vec<_> = body
            .lines
            .iter()
            .map(|line| (line.instrument.as_str(), line.elements.len()))
            .collect();
        assert_eq!(
            lines,
            [
                ("lead", 2),
                ("bass", 1),
                ("cello", 2),
                ("rhodes", 1),
                ("ebass", 1)
            ]
        );
        assert_eq!(body.cc_automations.len(), 1);
    }

    /// CCタイム形式を含むピッチドクリップのパーステスト
    /// Test parsing a pitched clip containing CC time-format automation
    #[test]
    fn test_pitched_clip_with_cc_time() {
        let input = r#"clip bass_a [bars 4] {
  bass c:3:4 eb::4
  vbass.cutoff 40@1.1-100@4.4
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Pitched(body) => {
                assert_eq!(body.lines.len(), 1);
                assert_eq!(body.cc_automations.len(), 1);
                match &body.cc_automations[0] {
                    crate::ast::clip_cc::CcAutomation::Time(time) => {
                        assert_eq!(time.target.instrument, "vbass");
                        assert_eq!(time.target.param, "cutoff");
                        assert_eq!(time.segments.len(), 1);
                        assert_eq!(time.segments[0].from.value, 40);
                        assert_eq!(time.segments[0].from.bar, 1);
                        assert_eq!(time.segments[0].from.beat, 1);
                    }
                    other => panic!("expected Time CC, got {:?}", other),
                }
            }
            _ => panic!("expected pitched"),
        }
    }

    /// CCステップ形式が引き続きパースできることのテスト
    /// Test that CC step-format automation still parses correctly
    #[test]
    fn test_pitched_clip_with_cc_step() {
        let input = r#"clip bass_b [bars 1] {
  bass c:3:4
  vbass.cutoff 0 10 20 30
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Pitched(body) => {
                assert_eq!(body.lines.len(), 1);
                assert_eq!(body.cc_automations.len(), 1);
                match &body.cc_automations[0] {
                    crate::ast::clip_cc::CcAutomation::Step(step) => {
                        assert_eq!(step.target.instrument, "vbass");
                        assert_eq!(step.target.param, "cutoff");
                        let expected: Vec<crate::parser::cell_normalize::CellToken<Option<u8>>> =
                            [0u8, 10, 20, 30]
                                .iter()
                                .map(|v| crate::parser::cell_normalize::CellToken::Cell(Some(*v)))
                                .collect();
                        assert_eq!(step.cells, expected);
                    }
                    other => panic!("expected Step CC, got {:?}", other),
                }
            }
            _ => panic!("expected pitched"),
        }
    }

    /// ドラムクリップでのCCタイム形式テスト
    /// Test CC time-format automation in drum clip
    #[test]
    fn test_drum_clip_with_cc_time() {
        let input = r#"clip drums_a [bars 1] {
  use tr808
  resolution 16
  bd    x...x...x...x...
  vdrum.cutoff 40@1.1-100@1.4
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Drum(body) => {
                assert_eq!(body.rows.len(), 1);
                assert_eq!(body.cc_automations.len(), 1);
                match &body.cc_automations[0] {
                    crate::ast::clip_cc::CcAutomation::Time(time) => {
                        assert_eq!(time.target.instrument, "vdrum");
                        assert_eq!(time.target.param, "cutoff");
                    }
                    other => panic!("expected Time CC, got {:?}", other),
                }
            }
            _ => panic!("expected drum"),
        }
    }

    /// `|` 拍境界スナップが PitchedElement::PipeSnap としてパースされる
    /// `|` parses as PitchedElement::PipeSnap.
    #[test]
    fn test_pitched_pipe_snap() {
        let input = r#"clip bass_pipe [bars 1] {
  bass c:3:8 c | c c
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Pitched(body) => {
                assert_eq!(body.lines.len(), 1);
                let elems = &body.lines[0].elements;
                // c c | c c → 5 要素
                assert_eq!(elems.len(), 5);
                assert!(matches!(elems[2], PitchedElement::PipeSnap));
            }
            _ => panic!("expected pitched"),
        }
    }

    /// 末尾の `|` も認識される
    /// Trailing `|` is recognized.
    #[test]
    fn test_pitched_trailing_pipe_snap() {
        let input = r#"clip bass_pipe [bars 1] {
  bass c:3:8 c |
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Pitched(body) => {
                let elems = &body.lines[0].elements;
                assert_eq!(elems.len(), 3);
                assert!(matches!(elems[2], PitchedElement::PipeSnap));
            }
            _ => panic!("expected pitched"),
        }
    }

    #[test]
    fn test_multiline_pitched() {
        let input = r#"clip bass_a [bars 2] {
  bass c:3:8 c eb f::4 g::2
  bass ab:3:8 g f eb::4 c::2
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Pitched(body) => {
                assert_eq!(body.lines.len(), 2);
                assert_eq!(body.lines[0].instrument, "bass");
                assert_eq!(body.lines[1].instrument, "bass");
            }
            _ => panic!("expected pitched"),
        }
    }

    /// drum 行に新仕様 `|` (拍境界スナップ) を入れた場合の挙動を検証する。
    /// 行の途中で `|` を入れて 1 拍だけ書き、その先を `>3` で 3 小節目頭に
    /// ジャンプして 2 音だけ書く。 resolution = 16 (1 小節 16 セル) なので
    /// 全体は最終的に 3 小節目末尾までで 48 セル相当 (= bar 3 末尾 = step 47)
    /// が埋まる…のではなく、 `expand_bar_jump_cells` の `total_steps = None`
    /// は `steps_per_bar` (= 16) の倍数に切り上げるため、最終長は 48 セル。
    ///
    /// Verify drum row supports new `|` (beat-boundary snap) and `>N`
    /// (bar-absolute jump).
    #[test]
    fn test_drum_row_with_pipe_and_bar_jump() {
        let input = r#"clip drums_b [bars 4] {
  use tr808
  resolution 16
  bd    x.| >3 xx
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Drum(body) => {
                assert_eq!(body.rows.len(), 1);
                let hits = &body.rows[0].hits;
                // 期待:
                //   step 0..2  = [Normal, Rest]   (x.)
                //   step 2..4  = [Rest, Rest]      (| で 4 セル境界まで埋め)
                //   step 4..32 = 全 Rest          (bar 2 = `.` 埋め)
                //   step 32..34 = [Normal, Normal] (>3 で bar 3 頭、xx)
                //   step 34..48 = 全 Rest          (bar 3 末尾までの埋め)
                // total_steps = None なので 48 (= 3 bar 分) で揃う。
                assert_eq!(hits.len(), 48, "3 bar (48 セル) に切り上げられるはず");
                use crate::ast::clip_drum::HitSymbol::*;
                assert_eq!(hits[0], Normal);
                assert_eq!(hits[1], Rest);
                assert_eq!(hits[2], Rest);
                assert_eq!(hits[3], Rest);
                // bar 1 末尾と bar 2 は全 Rest。
                for (i, h) in hits.iter().enumerate().take(32).skip(4) {
                    assert_eq!(*h, Rest, "bar1 末尾 / bar2 は Rest のはず (idx={i})");
                }
                assert_eq!(hits[32], Normal);
                assert_eq!(hits[33], Normal);
                for (i, h) in hits.iter().enumerate().take(48).skip(34) {
                    assert_eq!(*h, Rest, "bar3 末尾は Rest のはず (idx={i})");
                }
            }
            _ => panic!("expected drum"),
        }
    }

    /// `|` 超過時の切り落とし: 1 拍 = 4 セルなのに `x x x x x |` と 5 セル書いて
    /// `|` で 1 拍境界に強制スナップすると、末尾 1 セルが切り落とされる。
    /// Truncation on overrun: 5 cells + `|` → 4 cells.
    #[test]
    fn test_drum_row_pipe_truncates_overrun() {
        let input = r#"clip drums_c [bars 1] {
  use tr808
  resolution 16
  bd    xxxxx|
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Drum(body) => {
                let hits = &body.rows[0].hits;
                // 5 セル → 4 セルに切り落とし。`total_steps = None` で
                // steps_per_bar (= 16) の倍数に切り上げ → 最終 16 セル。
                assert_eq!(hits.len(), 16);
                use crate::ast::clip_drum::HitSymbol::*;
                assert_eq!(hits[0], Normal);
                assert_eq!(hits[1], Normal);
                assert_eq!(hits[2], Normal);
                assert_eq!(hits[3], Normal);
                // 5 セル目はカット。残りは Rest 埋め。
                for (i, h) in hits.iter().enumerate().take(16).skip(4) {
                    assert_eq!(*h, Rest, "idx={i} は Rest のはず");
                }
            }
            _ => panic!("expected drum"),
        }
    }

    /// drum row の行末 `\` で次行へ継続できる。
    /// 8 小節分のステップを 2 行に分けて書いても、論理的には 1 row として
    /// パースされる。
    ///
    /// Backslash-continuation lets a drum row span multiple physical lines.
    #[test]
    fn test_drum_row_backslash_continuation() {
        // bars=2 / resolution 16 → 32 ステップを 16+16 で 2 行に分割。
        let input = r#"clip drums_x [bars 2] {
  use tr808
  resolution 16
  ch  xxxxxxxxxxxxxxxx \
      xxxxxxxxxxxxxxxx
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Drum(body) => {
                assert_eq!(body.rows.len(), 1, "1 row として認識されるべき");
                let row = &body.rows[0];
                assert_eq!(row.instrument, "ch");
                assert_eq!(row.hits.len(), 32, "32 ステップ連結されるべき");
                use crate::ast::clip_drum::HitSymbol::Normal;
                for (i, h) in row.hits.iter().enumerate() {
                    assert_eq!(*h, Normal, "idx={i} は Normal のはず");
                }
            }
            _ => panic!("expected drum"),
        }
    }

    /// drum row の継続は 3 行以上にも対応する。
    /// More than two physical lines also concatenate correctly.
    #[test]
    fn test_drum_row_backslash_continuation_three_lines() {
        let input = r#"clip drums_x [bars 3] {
  use tr808
  resolution 16
  ch  xxxxxxxxxxxxxxxx \
      xxxxxxxxxxxxxxxx \
      xxxxxxxxxxxxxxxx
}"#;
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Drum(body) => {
                assert_eq!(body.rows.len(), 1);
                assert_eq!(body.rows[0].hits.len(), 48);
            }
            _ => panic!("expected drum"),
        }
    }

    /// `\` の後に余分な空白があっても継続する。
    /// Trailing whitespace after `\` is permitted.
    #[test]
    fn test_drum_row_backslash_with_trailing_space() {
        let input = "clip d [bars 2] {\n  use tr808\n  resolution 16\n  ch  xxxxxxxxxxxxxxxx \\   \n      xxxxxxxxxxxxxxxx\n}";
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Drum(body) => {
                assert_eq!(body.rows[0].hits.len(), 32);
            }
            _ => panic!("expected drum"),
        }
    }

    /// 繰り返しグループ `(...)*N` の中身でも `arp(...)` が ChordName に保持される。
    /// 以前は `parse_repetition_content` が arp を取りこぼし、`arp(random:8)` が
    /// 余計な A ノート + 休符に誤パースされていた（回帰防止）。
    ///
    /// `arp(...)` must survive inside a repetition group `(...)*N`. Previously
    /// `parse_repetition_content` dropped the arpeggio and mis-parsed
    /// `arp(random:8)` into a stray A note plus a rest.
    #[test]
    fn repetition_content_preserves_arpeggio() {
        use crate::ast::clip_arpeggio::ArpeggioDirection;
        let elems = parse_repetition_content("cm7:4:4 arp(random:8)").unwrap();
        // ChordName ただ1要素（余計なノート/休符が混入しない）
        assert_eq!(
            elems.len(),
            1,
            "expected exactly one element, got {elems:?}"
        );
        match &elems[0] {
            PitchedElement::Note(
                NoteEvent::ChordName {
                    suffix, arpeggio, ..
                },
                _,
                _,
            ) => {
                assert_eq!(*suffix, ChordSuffix::Min7);
                let arp = arpeggio.as_ref().expect("arpeggio should be Some");
                assert_eq!(arp.direction, ArpeggioDirection::Random);
            }
            other => panic!("expected ChordName with arpeggio, got {other:?}"),
        }
    }

    /// ネストした繰り返し `((...)*N)` が内側から評価されるよう、内側の `Repetition`
    /// が `Repetition` ノードとして保持される。中身を再帰的にパースすると arp も残る。
    ///
    /// Nested repetition keeps the inner group as a `Repetition` node so it is
    /// expanded inside-out; recursively parsing its content still yields the arp.
    #[test]
    fn repetition_content_supports_nested_group_with_arp() {
        use crate::ast::clip_arpeggio::ArpeggioDirection;
        // 外側の中身 = `(cm7 arp(up:8))*2`
        let outer = parse_repetition_content("(cm7 arp(up:8))*2").unwrap();
        assert_eq!(outer.len(), 1);
        let inner_content = match &outer[0] {
            PitchedElement::Repetition(rep) => {
                assert_eq!(rep.count, 2);
                rep.content.clone()
            }
            other => panic!("expected nested Repetition, got {other:?}"),
        };
        // 内側を再帰的にパースしても arp が保持される
        let inner = parse_repetition_content(&inner_content).unwrap();
        assert_eq!(inner.len(), 1);
        match &inner[0] {
            PitchedElement::Note(NoteEvent::ChordName { arpeggio, .. }, _, _) => {
                let arp = arpeggio.as_ref().expect("arpeggio should be Some");
                assert_eq!(arp.direction, ArpeggioDirection::Up);
            }
            other => panic!("expected ChordName with arpeggio, got {other:?}"),
        }
    }

    // --- 確率行の循環タイル (tile_probability_to_len) テスト ---

    /// 確率行がヒット行より短い場合、循環 (タイル) で hit 長まで埋められる。
    /// `..1.` (4 セル) を 8 セルへ → `..1...1.`。
    #[test]
    fn tile_probability_shorter_is_repeated() {
        // `.` = 100, `1` = 10
        let prob = vec![100, 100, 10, 100];
        let tiled = tile_probability_to_len(&prob, 8);
        assert_eq!(tiled, vec![100, 100, 10, 100, 100, 100, 10, 100]);
    }

    /// 割り切れない長さでも循環の途中で打ち切られる。
    /// `..1.` (4 セル) を 6 セルへ → `..1...`（5,6 セル目は循環先頭の `.`,`.`）。
    #[test]
    fn tile_probability_non_divisible_length() {
        let prob = vec![100, 100, 10, 100];
        let tiled = tile_probability_to_len(&prob, 6);
        assert_eq!(tiled, vec![100, 100, 10, 100, 100, 100]);
    }

    /// 確率行とヒット行が同長なら値は変化しない。
    #[test]
    fn tile_probability_same_length_unchanged() {
        let prob = vec![100, 10, 100, 50];
        let tiled = tile_probability_to_len(&prob, 4);
        assert_eq!(tiled, prob);
    }

    /// 確率行がヒット行より長い場合は hit 長へ切り詰める。
    #[test]
    fn tile_probability_longer_is_truncated() {
        let prob = vec![100, 10, 100, 50, 30, 20];
        let tiled = tile_probability_to_len(&prob, 4);
        assert_eq!(tiled, vec![100, 10, 100, 50]);
    }

    /// 空の確率行は target 長ぶんの 100 (=常に発音) で埋め、ゼロ除算しない。
    #[test]
    fn tile_probability_empty_fills_with_100() {
        let prob: Vec<u8> = vec![];
        let tiled = tile_probability_to_len(&prob, 3);
        assert_eq!(tiled, vec![100, 100, 100]);
    }

    /// E2E: `(x.x.) * 8` + 短い確率行 `..1.` が、parse 後に
    /// 32 セルへ循環タイルされ、各 `x.x.` の 3 セル目 (index 2,6,10,…) が 10。
    #[test]
    fn drum_probability_row_tiled_to_hits_via_parse() {
        let input =
            "clip d [bars 2] {\n  use tr808\n  resolution 16\n  cp (x.x.) * 8\n     ..1.\n}";
        let (rest, clip) = parse_clip(input).unwrap();
        assert_eq!(rest, "");
        match &clip.body {
            ClipBody::Drum(body) => {
                let row = &body.rows[0];
                assert_eq!(row.hits.len(), 32, "hits は (x.x.)*8 = 32 セル");
                let prob = row
                    .probability
                    .as_ref()
                    .expect("probability should be Some");
                assert_eq!(prob.len(), 32, "probability も hit 長 32 へ揃うはず");
                // `..1.` の循環: index % 4 == 2 が 10、それ以外は 100。
                for (i, p) in prob.iter().enumerate() {
                    let expected = if i % 4 == 2 { 10 } else { 100 };
                    assert_eq!(*p, expected, "index={i} の確率が想定と異なる");
                }
            }
            _ => panic!("expected drum"),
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
