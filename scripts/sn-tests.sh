#!/usr/bin/env bash
# Compiles Scala Native's shared unit tests (ref/scala-native) with its JUnit plugin plus
# tests/junit/*.scala into NIR under tmp/sn-tests/nir, and copies the JUnit runtime jars
# into ref/libs. Usage: scripts/sn-tests.sh [all | test dirs relative to unit-tests/shared/src/test/scala]
# `all` compiles every test directory of Scala Native's build, each into its own directory of src.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
tests=$root/ref/scala-native/unit-tests
work=$root/tmp/sn-tests
dirs=("${@:-scala}")
suffix=$([ "$(uname)" = Darwin ] && echo dylib || echo so)
# The test natives call the runtime's (`scalanative_GC_collect`), bound when the VM loads them.
undefined=$([ "$(uname)" = Darwin ] && echo "-undefined dynamic_lookup" || true)

# The JDK the tests are compiled against: the reference JDK of docs/conformance.md.
jdk=21
scala_minor=9

# Prints the test directories Scala Native 0.5.13's build compiles for Scala 3.$scala_minor on JDK
# $jdk, from `shared/src/test` and `native/src/test`: `MultiScalaProject.sharedSourceDirsForConfig`
# (`scala`, `scala-3`, `scala-2.13+`, `scala-3.9+`) and `Settings.javaVersionSharedTestSources`
# (`require-scalaV`, `require-jdkN`, `require-scalaV-jdkN` for N in 9..$jdk).
test_dirs() {
  local base d n v
  local versions=(3)
  for ((v = 0; v <= scala_minor; v++)); do versions+=("3.$v"); done
  for base in "$tests/shared/src/test" "$tests/native/src/test"; do
    for d in scala scala-3 scala-2.13+ scala-3.9+; do echo "$base/$d"; done
    for ((n = 9; n <= jdk; n++)); do
      for v in "${versions[@]}"; do
        echo "$base/require-scala$v"
        echo "$base/require-jdk$n"
        echo "$base/require-scala$v-jdk$n"
      done
    done
  done | awk '!seen[$0]++' | while read -r d; do [ -d "$d" ] && echo "$d"; done
}
# nativelib's `scala-3.9+` sources, which the SafeZone tests compile against: the published
# nativelib jar, built with Scala 3.3, holds the `scala-pre-3.9` stub without the `SafeZone` object.
# Compiled with the tests, their NIR is left out of the tests'.
safe_zone=$root/ref/scala-native/nativelib/src/main/scala-3.9+

rm -rf "$work/src" "$work/nir"
mkdir -p "$work/src" "$work/nir"
if [ "${dirs[0]}" = all ]; then
  # Out of a directory named `test`, which scala-cli would compile as test sources.
  for d in $(test_dirs); do
    to=$work/src/$(basename "$(dirname "$(dirname "$(dirname "$d")")")")-$(basename "$d")
    mkdir -p "$to"
    cp -R "$d/." "$to/"
  done
  mkdir -p "$work/src/nativelib-scala-3.9+"
  cp -R "$safe_zone/." "$work/src/nativelib-scala-3.9+/"
  cp "$tests"/native/src/test/resources/scala-native/*.c "$work/src/"
  # shellcheck disable=SC2086
  cc -shared -fPIC -w $undefined -o "$work/libsntest.$suffix" "$tests"/native/src/test/resources/scala-native/*.c
  for t in $(find "$work/src" -name '*.scala.template'); do
    out=${t%.template}
    cp "$t" "$out"
    for ((v = 9; v <= jdk; v++)); do
      sed -i.bak -e "s|/\* >>REQUIRE-JDK-$v||g" -e "s|<<REQUIRE-JDK-$v \*/||g" "$out"
    done
    rm -f "$out.bak" "$t"
  done
  scala-cli run --quiet ${CI:+--server=false} "$root/scripts/varhandle-tests.scala" -- \
    "$tests/shared/src/test/require-jdk9/org/scalanative/testsuite/javalib/invoke" "$work/src/varhandle"
else
  for d in "${dirs[@]}"; do
    mkdir -p "$work/src/$d"
    cp -R "$tests/shared/src/test/scala/$d/." "$work/src/$d/"
  done
  mkdir -p "$work/src/utils"
  cp "$tests"/shared/src/test/scala/utils/{AssertThrows,AssumesHelper}.scala "$work/src/utils/"
  cp "$tests/native/src/test/scala/org/scalanative/testsuite/utils/Platform.scala" "$work/src/utils/"
fi
cp "$root"/tests/junit/*.scala "$work/src/"

cd "$work"
source "$root/versions.env"
sn=$UPSTREAM_SCALA_NATIVE
opts=(--power --native --native-version "$sn" -S "3.$scala_minor.0" --jvm "$jdk"
  --dep "org.scala-native::junit-runtime::$sn"
  --compiler-plugin "org.scala-native:::junit-plugin:$sn")
[ -n "${CI:-}" ] && opts+=(--server=false)
scala-cli compile "${opts[@]}" src
classes=$(find src/.scala-build -path '*/classes/main' -type d | head -1)
(cd "$classes" && find . -name '*.nir' | cpio -pdm --quiet "$work/nir")
(cd "$safe_zone" && find . -name '*.scala') | while read -r f; do rm -f "$work/nir/${f%.scala}"{,'$'*}.nir; done
for jar in $(scala-cli compile "${opts[@]}" --print-class-path src | tr ':' '\n' | grep -E 'junit-runtime|test-interface'); do
  cp "$jar" "$root/ref/libs/"
done
echo "$(find "$work/nir" -name '*bootstrapper*.nir' | wc -l | tr -d ' ') test classes in $work/nir"
