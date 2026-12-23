#!/usr/bin/env bash
# scripts/is-main-head.sh のテスト
#
# 一時的なリモートリポジトリと、それを clone した作業コピーを作って実行する。
#
# Tests for scripts/is-main-head.sh, run in a clone of a temporary remote.
#
# 使い方 / Usage: bash scripts/tests/test-is-main-head.sh
set -u

# テスト対象のスクリプト / script under test
SCRIPT="$(cd "$(dirname "$0")/.." && pwd)/is-main-head.sh"
# 成功・失敗件数 / pass and fail counters
PASS=0
FAIL=0
# 一時的なリモートと作業コピーの置き場所 / holds the temporary remote and clone
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# 作業コピーで git を実行する / runs git in the clone
g() {
  git -C "$WORK/clone" -c user.name=test -c user.email=test@example.com -c commit.gpgsign=false "$@"
}

# スクリプトを実行して、標準出力と終了コードを検証する
#
# Arguments:
#   $1 - テスト名 / test name
#   $2 - 期待する標準出力 / expected stdout
#   $3 - 期待する終了コード / expected exit code
#   残り - スクリプトの引数 / script arguments
assert_run() {
  local name="$1" expected="$2" expected_code="$3" out code
  shift 3
  out="$(cd "$WORK/clone" && bash "$SCRIPT" "$@" 2>/dev/null)"
  code=$?
  if [ "$out" = "$expected" ] && [ "$code" -eq "$expected_code" ]; then
    echo "ok:   $name"
    PASS=$((PASS + 1))
  else
    echo "FAIL: $name (got '$out' exit $code, expected '$expected' exit $expected_code)"
    FAIL=$((FAIL + 1))
  fi
}

git init -q --bare -b main "$WORK/remote.git"
git clone -q "$WORK/remote.git" "$WORK/clone" 2>/dev/null
g checkout -q -B main
g commit -q --allow-empty -m first
OLD="$(g rev-parse HEAD)"
g commit -q --allow-empty -m second
HEAD_SHA="$(g rev-parse HEAD)"
g push -q origin main main:feature main:foo/main

assert_run "main の先頭なら true" true 0 refs/heads/main "$HEAD_SHA"
assert_run "main の古い commit なら false" false 0 refs/heads/main "$OLD"
assert_run "main と同じ commit でも作業ブランチなら false" false 0 refs/heads/feature "$HEAD_SHA"
assert_run "名前が main で終わる別ブランチなら false" false 0 refs/heads/foo/main "$HEAD_SHA"
assert_run "main という名前のタグなら false" false 0 refs/tags/main "$HEAD_SHA"

# 手元の clone が古くても、リモートの今の先頭と比べる
# compares with the current remote head even when the clone is stale
git clone -q "$WORK/remote.git" "$WORK/other"
git -C "$WORK/other" -c user.name=test -c user.email=test@example.com -c commit.gpgsign=false commit -q --allow-empty -m third
git -C "$WORK/other" push -q origin main
assert_run "実行中に main が進んでいたら false" false 0 refs/heads/main "$HEAD_SHA"

assert_run "引数が足りなければ失敗" "" 2 refs/heads/main
g remote set-url origin "$WORK/missing.git"
assert_run "リモートを読めなければ失敗" "" 1 refs/heads/main "$HEAD_SHA"

echo
echo "passed: $PASS, failed: $FAIL"
[ "$FAIL" -eq 0 ]
