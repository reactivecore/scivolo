#!/usr/bin/env bash
# Downloads cargo-nextest 0.9.150 for macOS into tmp/tools/cargo-nextest-0.9.150 and checks its
# sha256.
set -euo pipefail
dir=$(cd "$(dirname "$0")/.." && pwd)/tmp/tools/cargo-nextest-0.9.150
bin=$dir/cargo-nextest
if [ ! -x "$bin" ]; then
  mkdir -p "$dir"
  curl --proto '=https' -sSfL \
    https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-0.9.150/cargo-nextest-0.9.150-universal-apple-darwin.tar.gz \
    -o "$dir/nextest.tar.gz"
  echo "82a759b4d218d38359424196ab244c470e8f7c7d149c814fbbeef4d67c3c301a  $dir/nextest.tar.gz" | shasum -a 256 -c --quiet -
  tar -xzOf "$dir/nextest.tar.gz" cargo-nextest > "$bin.part"
  rm "$dir/nextest.tar.gz"
  chmod +x "$bin.part"
  mv "$bin.part" "$bin"
fi
