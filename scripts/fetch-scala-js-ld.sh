#!/usr/bin/env bash
# Downloads the Scala.js linker scala-js-ld 1.22.0 (VirtusLab scala-js-cli, a native image) for
# this machine into tmp/tools/scala-js-ld-1.22.0, checks its sha256 and prints its path. There is
# none for Linux arm64.
set -euo pipefail
dir=$(cd "$(dirname "$0")/.." && pwd)/tmp/tools/scala-js-ld-1.22.0
bin=$dir/scala-js-ld
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) asset=scala-js-ld-aarch64-apple-darwin.gz
    sum=982787fa8f110f82c8438b0d832f24830831c09744312dea4c529584555000c9 ;;
  Darwin-x86_64) asset=scala-js-ld-x86_64-apple-darwin.gz
    sum=271891c0377100fa5573fb93ab758ed9abfd505e9aec421d434d833c0baf2563 ;;
  Linux-x86_64) asset=scala-js-ld-x86_64-pc-linux.gz
    sum=3c8760b3ac22917bb8efeae5492c0e55b3e1aa672a71dbeb2e47f834599b0973 ;;
  *) echo "no scala-js-ld for $(uname -s) $(uname -m)" >&2; exit 1 ;;
esac
if [ ! -x "$bin" ]; then
  mkdir -p "$dir"
  curl --proto '=https' -sSfL \
    "https://github.com/VirtusLab/scala-js-cli/releases/download/v1.22.0/$asset" -o "$bin.gz"
  if command -v sha256sum >/dev/null; then
    echo "$sum  $bin.gz" | sha256sum -c --quiet -
  else
    echo "$sum  $bin.gz" | shasum -a 256 -c --quiet -
  fi
  gunzip -f "$bin.gz"
  chmod +x "$bin"
fi
echo "$bin"
