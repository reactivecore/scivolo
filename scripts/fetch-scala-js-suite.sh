#!/usr/bin/env bash
# Checks out the test-suite and junit-async directories of Scala.js at the version of versions.env,
# whose tests scripts/sjs_suite.py compiles, into tmp/scala-js-<version> (a sparse clone) and prints
# its path.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
source "$root/versions.env"
repo=https://github.com/scala-js/scala-js.git
dir=$root/tmp/scala-js-$UPSTREAM_SCALAJS
tag=v$UPSTREAM_SCALAJS
commit=778dac00821647901080ae6833d02f1bf6453b12
if [ ! -d "$dir" ]; then
  git -c advice.detachedHead=false clone -q --depth 1 --branch "$tag" --filter=blob:none --sparse "$repo" "$dir"
  git -C "$dir" sparse-checkout set test-suite junit-async
fi
if [ "$(git -C "$dir" rev-parse HEAD)" != "$commit" ]; then
  echo "$dir is not at $tag ($commit)" >&2
  exit 1
fi
echo "$dir"
