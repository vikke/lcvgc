#!/usr/bin/env bash
# 掃除の対象にする古い `nightly-*` リリースのタグを、1 行に 1 つ出力する
#
# 新しさは発行日時（publishedAt）で比べる。作成日時（createdAt）はタグが指す commit の
# 日時なので、同じ commit を指すリリースどうしの順番が決まらない。
#
# Prints the tags of the old `nightly-*` releases to prune, one per line. Releases are
# ordered by publishedAt: createdAt is the date of the tagged commit, so it cannot
# order releases tagged at the same commit.
#
# 使い方 / Usage:
#   gh release list --json tagName,publishedAt | bash scripts/old-nightly-tags.sh <keep>
#   keep - 残す件数 / number of nightly releases to keep
# 終了コード / Exit status: 0 = 成功 / success, 2 = 引数の誤り / bad usage
set -euo pipefail

if [ "$#" -ne 1 ] || ! [[ "$1" =~ ^[0-9]+$ ]]; then
  echo "usage: $0 <keep>" >&2
  exit 2
fi

jq -r --argjson keep "$1" '
  map(select(.tagName | startswith("nightly-")))
  | sort_by(.publishedAt) | reverse | .[$keep:] | .[].tagName'
