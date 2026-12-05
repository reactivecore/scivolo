#!/usr/bin/env bash
# Checks out Scala Native at the version of versions.env, whose unit tests scripts/sn-tests.sh
# compiles and whose scalalib/ the published scalalib was built with, into ref/scala-native.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
source "$root/versions.env"
repo=https://github.com/scala-native/scala-native.git
dir=$root/ref/scala-native
tag=v$UPSTREAM_SCALA_NATIVE
commit=de14ea747ce5aa199d137bee41e1f7b9de8b0108
if [ ! -d "$dir" ]; then
  git clone -q --depth 1 --branch "$tag" "$repo" "$dir"
fi
if [ ! -e "$dir/.git" ] || [ "$(git -C "$dir" rev-parse HEAD)" != "$commit" ]; then
  echo "$dir is not at $tag ($commit)" >&2
  exit 1
fi
