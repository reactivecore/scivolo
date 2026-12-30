#!/usr/bin/env bash
# Downloads the library jars the VM loads (Scala Native's) and the frontend reads (the Scala
# standard library's TASTy), the standard library's sources (`just lib-compile scalalib`), the
# Scala.js libraries scivolo-js links against (and the 1.22.0 ones crates/sjsir's round trip
# reads) and what `just instructions` compiles, from Maven Central into ref/libs and checks their
# sha256.
set -euo pipefail
dir=$(cd "$(dirname "$0")/.." && pwd)/ref/libs
mkdir -p "$dir"
repo=https://repo1.maven.org/maven2
while read -r sum path; do
  file=${path##*/}
  if [ ! -f "$dir/$file" ]; then
    curl --proto '=https' -sSfL "$repo/$path" -o "$dir/$file.part"
    mv "$dir/$file.part" "$dir/$file"
  fi
  if command -v sha256sum >/dev/null; then
    echo "$sum  $dir/$file" | sha256sum -c --quiet -
  else
    echo "$sum  $dir/$file" | shasum -a 256 -c --quiet -
  fi
done <<'EOF'
a57fe0b446baa562f9f1a5aab5cd671acf08a7527aafbbb4ae2383248d6d6c15 org/scala-native/auxlib_native0.5_3/0.5.13/auxlib_native0.5_3-0.5.13.jar
5db6f51d3975a42058a4fb0d2c27d2e6fe8d6b943aeb2f8c97e7b7b4df7d0d07 org/scala-native/clib_native0.5_3/0.5.13/clib_native0.5_3-0.5.13.jar
fab39b1301be6f8f7978348c95c89ea9b9d9f1851b07cc2265271dd38a98f71b org/scala-native/javalib_native0.5_3/0.5.13/javalib_native0.5_3-0.5.13.jar
58a5ac17643df067c86d92eeeb352e48a70ade7f748bed3fbfc044440f579a62 org/scala-native/nativelib_native0.5_3/0.5.13/nativelib_native0.5_3-0.5.13.jar
3aee56a80b5a58ef4ff57427bad745372ec40c0d0901ce2fc35786460bc0d5bc org/scala-native/posixlib_native0.5_3/0.5.13/posixlib_native0.5_3-0.5.13.jar
f5b2f0c514421fe60d33d4eb39b4ff421f6ca79442e1d9b3c714a2a89ec77574 org/scala-native/windowslib_native0.5_3/0.5.13/windowslib_native0.5_3-0.5.13.jar
c88ec637dcf48c9dafeec117c1203891857813176727f77314737031c5c4d48e org/scala-native/scalalib_native0.5_3/3.9.0%2B0.5.13/scalalib_native0.5_3-3.9.0%2B0.5.13.jar
774667f9a119c14cfbb1fca4463de456482e5a74cf2e974440cc2a1d0c3d7caa org/scala-native/junit-runtime_native0.5_3/0.5.13/junit-runtime_native0.5_3-0.5.13.jar
83d0721532f1ce5fd3793f375b0e369fe4a31665bc488c6103f12c6427cd31d5 org/scala-native/test-interface_native0.5_3/0.5.13/test-interface_native0.5_3-0.5.13.jar
a11e4343f79349d35a4f217e326b097692083a06719d38235f18f22e47f9ed0a org/scala-native/test-interface-sbt-defs_native0.5_3/0.5.13/test-interface-sbt-defs_native0.5_3-0.5.13.jar
b844bf6fb3080c73df6b9c523b7a69b9ef4a980bb15e5c37c35443d1d0b0e0cd org/scala-lang/scala-library/3.9.0/scala-library-3.9.0.jar
6a1405c0b617e51f02a22ff63d6df1e572ab49c158e2aa9bccd0327d1a4ec1cc org/scala-lang/scala-library/3.9.0/scala-library-3.9.0-sources.jar
c79eb3cecabac4b6a04ea38c97049f655ab717ee6a8a0dfdae93e52203b95756 org/scala-js/scalajs-javalib/1.23.0/scalajs-javalib-1.23.0.jar
1a455701f5683d3bf7c509ebd80bc8f08f882fe478a9be1a87d6b65dea0642c2 org/scala-js/scalajs-scalalib_2.13/3.9.0/scalajs-scalalib_2.13-3.9.0.jar
1af50dc3a89e8b6d564a0bf87f65bcecbb6547a64bf2df4eb6713d43bef38482 org/scala-js/scalajs-library_2.13/1.23.0/scalajs-library_2.13-1.23.0.jar
04a107dae523ef0d8924c6769bd34b6a0f97433c7b586925b7475c60b104d720 org/scala-js/scalajs-junit-test-runtime_2.13/1.23.0/scalajs-junit-test-runtime_2.13-1.23.0.jar
47734f950e92ccfb51ec6383ff7e86e8b24a0be290d1e7c244ea0ef1693c2b36 org/scala-js/scalajs-test-interface_2.13/1.23.0/scalajs-test-interface_2.13-1.23.0.jar
aedc43bf2c51e66bc6c6ff2bd5ab0a7829788b6b601ca7271b0cf79cf5fb9caf org/scala-js/scalajs-javalib/1.22.0/scalajs-javalib-1.22.0.jar
b2d2299545962a3b8ae9e9e04dcc2a158a6ee3fbae9117ef3348a118a5192ede org/scala-js/scalajs-library_2.13/1.22.0/scalajs-library_2.13-1.22.0.jar
ec82dfca6c5963ef0fe578fc497921da25be654ba537b0fada3069571df6e8f8 org/scala-lang/tasty-core_3/3.9.0/tasty-core_3-3.9.0-sources.jar
04a4d1a6df374a5d03f1a0ac7048dcfd60be5c4032c42355032117c375b7f647 com/lihaoyi/upickle-core_3/4.4.3/upickle-core_3-4.4.3-sources.jar
39658649f90b631a4fd63187724f16ba8a045e1b10a513528f34517fb2edf98b com/lihaoyi/geny_3/1.1.1/geny_3-1.1.1.jar
EOF
