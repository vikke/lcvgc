#!/usr/bin/env bash
# push された commit が、リモートの main の今の先頭かどうかを判定する
#
# CI の release job が、`latest` リリースを更新してよいか決めるために使う。CI は
# 並行して動くので、手元の clone ではなくリモートの今の状態と比べる。
#
# Tells whether a pushed commit is the current head of main on the remote. The
# release job uses it to decide whether to update the `latest` release. CI runs may
# overlap, so it compares with the remote as it is now, not with the local clone.
#
# 使い方 / Usage: bash scripts/is-main-head.sh <ref> <sha>
#   ref - push された ref（例: refs/heads/main）/ pushed ref
#   sha - push された commit の完全な SHA / full SHA of the pushed commit
# 出力 / Output: true または false / `true` or `false`
# 終了コード / Exit status:
#   0 = 判定できた / decided, 1 = リモートを読めない / remote unreadable,
#   2 = 引数の誤り / bad usage
set -euo pipefail

# `latest` の元になるブランチ / the branch `latest` is built from
MAIN_REF="refs/heads/main"

if [ "$#" -ne 2 ]; then
  echo "usage: $0 <ref> <sha>" >&2
  exit 2
fi

if [ "$1" != "$MAIN_REF" ]; then
  echo false
  exit 0
fi

# リモートの main の先頭 / head of main on the remote
if ! head="$(git ls-remote --exit-code origin "$MAIN_REF" | cut -f1)"; then
  echo "cannot read $MAIN_REF from origin" >&2
  exit 1
fi

if [ "$head" = "$2" ]; then
  echo true
else
  echo false
fi
