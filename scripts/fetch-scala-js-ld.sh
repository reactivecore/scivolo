#!/usr/bin/env bash
# Downloads the Scala.js linker scala-js-ld of the Scala.js version of versions.env (VirtusLab
# scala-js-cli, a native image) for this machine into tmp/tools/scala-js-ld-<version>, checks its
# sha256 and prints its path. There is none for Linux arm64.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
source "$root/versions.env"
dir=$root/tmp/tools/scala-js-ld-$UPSTREAM_SCALAJS
bin=$dir/scala-js-ld
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) asset=scala-js-ld-aarch64-apple-darwin.gz
    sum=192d6a95e9a0d8670976ac19a7e5570275b8f49e2abaf39bc7cc9ce6275076c7 ;;
  Darwin-x86_64) asset=scala-js-ld-x86_64-apple-darwin.gz
    sum=6702c1d013cc7b7d30dce7555f3ef0012d274be1b76ba3c94c19f699c7caf0f4 ;;
  Linux-x86_64) asset=scala-js-ld-x86_64-pc-linux.gz
    sum=ac1a3c3cf4911d33776361749d755d6522aae04c110b31268392d5233163cedf ;;
  *) echo "no scala-js-ld for $(uname -s) $(uname -m)" >&2; exit 1 ;;
esac
if [ ! -x "$bin" ]; then
  mkdir -p "$dir"
  curl --proto '=https' -sSfL \
    "https://github.com/VirtusLab/scala-js-cli/releases/download/v$UPSTREAM_SCALAJS/$asset" -o "$bin.gz"
  if command -v sha256sum >/dev/null; then
    echo "$sum  $bin.gz" | sha256sum -c --quiet -
  else
    echo "$sum  $bin.gz" | shasum -a 256 -c --quiet -
  fi
  gunzip -f "$bin.gz"
  chmod +x "$bin"
fi
echo "$bin"
