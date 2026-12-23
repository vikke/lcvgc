#!/usr/bin/env bash
# PreToolUse hook: gh pr ready の前に、バージョンインクリメントの確認をユーザーに求める
#
# PR は draft で作り、作業が全て終わってから gh pr ready で draft を解除する。
# Claude Code が Bash ツールで gh pr ready を実行しようとしたとき、
# permissionDecision "ask" を返して、実行前にユーザーの確認を挟む。
# 確認画面には、バージョンを確認すべきコンポーネントの一覧を理由として表示する。
#
# PRs are created as drafts and marked ready once all work is done. Before
# Claude runs `gh pr ready`, returns permissionDecision "ask" so the user
# confirms the version bump of each affected component first.
#
# 入力 / Input: 標準入力の hook JSON（tool_input.command を使う）
#               hook JSON on stdin (uses tool_input.command)
# 出力 / Output: gh pr ready のときだけ hookSpecificOutput の JSON を標準出力に書く
#                hookSpecificOutput JSON on stdout, only for `gh pr ready`
# 終了コード / Exit status: 常に 0 / always 0
set -u

# Bash ツールに渡されたコマンド / the Bash command
CMD="$(jq -r '.tool_input.command // empty')"

# gh pr ready の呼び出しを、引数ごと次の区切り（; & |）まで取り出す。
# 行頭または ; & | ( の直後に現れるものだけを対象にし、draft に戻す --undo は除く。
# Extract each `gh pr ready` call with its arguments, up to the next separator;
# `--undo` (back to draft) is excluded.
READY_CALLS="$(grep -oE '(^|[;&|(])[[:space:]]*gh([[:space:]]+(-R|--repo)[[:space:]]+[^[:space:]]+)*[[:space:]]+pr[[:space:]]+ready([[:space:]][^;&|)]*|$|[;&|)])' <<<"$CMD" |
  grep -vE -- '[[:space:]]--undo([[:space:]]|$)')"
if [ -z "$READY_CALLS" ]; then
  exit 0
fi

# 確認画面に出す理由 / reason shown in the confirmation prompt
REASON='【バージョン確認】main へ入る変更なら、関連コンポーネントのバージョンインクリメント (major / minor / patch / 不要) をユーザーに確認済みか確かめてください。
対象: lcvgc = crates/lcvgc/Cargo.toml / lcvgc.nvim = ../lcvgc.nvim/lua/lcvgc/init.lua
[Version check] If this change goes to main, confirm the version bump of each affected component with the user.'

jq -n --arg reason "$REASON" '{
  hookSpecificOutput: {
    hookEventName: "PreToolUse",
    permissionDecision: "ask",
    permissionDecisionReason: $reason
  }
}'
