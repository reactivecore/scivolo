#!/usr/bin/env bash
# Runs the JUnit tests built by scripts/sn-tests.sh in the VM. Arguments select test classes by
# name part; `-part` excludes. SCIVOLO_TIMEOUT (seconds, default 60) stops a hanging run.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
source "$root/versions.env"
export SCIVOLO_LIBS=${SCIVOLO_LIBS:-$root/ref/libs}
suffix=$([ "$(uname)" = Darwin ] && echo dylib || echo so)
export SCIVOLO_NATIVE_LIBS=${SCIVOLO_NATIVE_LIBS:-$root/tmp/sn-tests/libsntest.$suffix}
export SCIVOLO_TIMEOUT=${SCIVOLO_TIMEOUT:-60}
# Keeps the PATH directories this user can search; a command missing from all of them is then
# not found (ENOENT) instead of not permitted (EACCES).
searchable=()
IFS=: read -ra dirs <<<"$PATH"
for d in "${dirs[@]}"; do
  if [ -n "$d" ] && [ -d "$d" ] && [ -x "$d" ]; then searchable+=("$d"); else echo "sn-run: PATH without '$d'" >&2; fi
done
PATH=$(IFS=:; echo "${searchable[*]}")
# Tests find their resource files relative to the Scala Native repository root.
cd "$root/ref/scala-native"
# The environment Scala Native's build gives its tests (project/Settings.scala, Test / envVars).
export USER=${USER:-$(id -un)} HOME=${HOME:-$(cd ~ && pwd)}
export SCALA_NATIVE_ENV_WITH_EQUALS='1+1=2' SCALA_NATIVE_ENV_WITHOUT_VALUE=
export SCALA_NATIVE_ENV_WITH_UNICODE=$(printf '\342\206\222')
export SCALA_NATIVE_USER_DIR=$(pwd -P)
exec "$root/target/release/scivolo" --cp "$root/tmp/sn-tests/nir" \
  --cp unit-tests/shared/src/test/resources --cp unit-tests/native/src/test/resources \
  --cp "$SCIVOLO_LIBS/junit-runtime_native0.5_3-$UPSTREAM_SCALA_NATIVE.jar" \
  --cp "$SCIVOLO_LIBS/test-interface-sbt-defs_native0.5_3-$UPSTREAM_SCALA_NATIVE.jar" \
  runner "$@"
