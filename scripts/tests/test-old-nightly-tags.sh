#!/usr/bin/env bash
# scripts/old-nightly-tags.sh のテスト
#
# `gh release list` と同じ形の JSON を標準入力に渡し、出力されるタグを検証する。
#
# Tests for scripts/old-nightly-tags.sh. JSON shaped like the output of
# `gh release list` is piped on stdin, and the printed tags are checked.
#
# 使い方 / Usage: bash scripts/tests/test-old-nightly-tags.sh
set -u

# テスト対象のスクリプト / script under test
SCRIPT="$(cd "$(dirname "$0")/.." && pwd)/old-nightly-tags.sh"
# 成功・失敗件数 / pass and fail counters
PASS=0
FAIL=0

# スクリプトを実行して、標準出力と終了コードを検証する
#
# Arguments:
#   $1 - テスト名 / test name
#   $2 - 標準入力に渡す JSON / JSON for stdin
#   $3 - 期待する標準出力（空白区切りのタグ）/ expected tags, space separated
#   $4 - 期待する終了コード / expected exit code
#   残り - スクリプトの引数 / script arguments
assert_tags() {
  local name="$1" json="$2" expected="$3" expected_code="$4" out code
  shift 4
  out="$(bash "$SCRIPT" "$@" <<<"$json" 2>/dev/null)"
  code=$?
  out="$(tr '\n' ' ' <<<"$out" | sed 's/ *$//')"
  if [ "$out" = "$expected" ] && [ "$code" -eq "$expected_code" ]; then
    echo "ok:   $name"
    PASS=$((PASS + 1))
  else
    echo "FAIL: $name (got '$out' exit $code, expected '$expected' exit $expected_code)"
    FAIL=$((FAIL + 1))
  fi
}

# リリース 1 件の JSON を作る / builds the JSON of one release
#
# Arguments:
#   $1 - タグ / tag, $2 - 発行時刻 HH:MM / publish time
release() {
  printf '{"tagName":"%s","createdAt":"2026-01-01T00:00:00Z","publishedAt":"2026-01-01T%s:00Z"}' "$1" "$2"
}

# 作成日時がすべて同じで、発行日時だけが違う 4 件（新しい順）と latest
# four nightlies sharing createdAt, newest first, plus `latest`
A="$(release nightly-a 04:00)"
B="$(release nightly-b 03:00)"
C="$(release nightly-c 02:00)"
D="$(release nightly-d 01:00)"
LATEST="$(release latest 00:00)"

assert_tags "作成日時が同じでも、発行が古いものを選ぶ" "[$A,$B,$C,$D]" "nightly-d" 0 3
assert_tags "入力の順番に影響されない" "[$D,$B,$A,$C]" "nightly-d" 0 3
assert_tags "複数あれば全部出す" "[$A,$B,$C,$D]" "nightly-c nightly-d" 0 2
assert_tags "残す件数以下なら何も出さない" "[$A,$B,$C]" "" 0 3
assert_tags "latest は数えず、消さない" "[$LATEST,$A,$B,$C]" "" 0 3
assert_tags "リリースが無ければ何も出さない" "[]" "" 0 3
assert_tags "引数が無ければ失敗" "[$A]" "" 2
assert_tags "残す件数が数値でなければ失敗" "[$A]" "" 2 abc
assert_tags "残す件数が空なら失敗" "[$A]" "" 2 ""

echo
echo "passed: $PASS, failed: $FAIL"
[ "$FAIL" -eq 0 ]
