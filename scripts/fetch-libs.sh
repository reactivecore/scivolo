#!/usr/bin/env bash
# Downloads the library jars the VM loads (Scala Native's) and the frontend reads (the Scala
# standard library's TASTy), the standard library's sources (`just lib-compile scalalib`) and the
# Scala.js libraries scivolo-js links against (and the 1.22.0 ones crates/sjsir's round trip
# reads), from Maven Central into ref/libs and checks their sha256.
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
f3bd2ead9788b9c90b2758e2e1f4988168b0b65674a7a1affc485ab4661a1c29 org/scala-native/auxlib_native0.5_3/0.5.12/auxlib_native0.5_3-0.5.12.jar
c1d1ae542473bfdfacd1f27c41db2f6eae7ce665a0a61500e61d3b0e307fdad0 org/scala-native/clib_native0.5_3/0.5.12/clib_native0.5_3-0.5.12.jar
1a643e587e7e4da38a6ce989a7541df2bf5a6d290372e50765e0c78d21695af4 org/scala-native/javalib_native0.5_3/0.5.12/javalib_native0.5_3-0.5.12.jar
b05fe9855ca50ac60854de6700f518e031df76c85021727505dab660d8757886 org/scala-native/nativelib_native0.5_3/0.5.12/nativelib_native0.5_3-0.5.12.jar
25d292daace63da5b468d82bf0f830ca381800b69c364d18f714f18f95cd5dde org/scala-native/posixlib_native0.5_3/0.5.12/posixlib_native0.5_3-0.5.12.jar
88a5664596bfb750c57946cae4c9adac30f3e696d3c57667fa57c2fdd06badac org/scala-native/windowslib_native0.5_3/0.5.12/windowslib_native0.5_3-0.5.12.jar
50fe972cf958bbb0f350a2aa0f16916f2ed8089232331e00a7004321576652cf org/scala-native/scalalib_native0.5_3/3.9.0%2B0.5.12/scalalib_native0.5_3-3.9.0%2B0.5.12.jar
1070897b760622f5da4a72dc80d9b6b88ac9955a1c74980f63cd0ef9b3c31ff4 org/scala-native/junit-runtime_native0.5_3/0.5.12/junit-runtime_native0.5_3-0.5.12.jar
15627a87c6c7622ba8e2c7bfd71f10c23b3b325247488c46ceed6c109e5fd38e org/scala-native/test-interface_native0.5_3/0.5.12/test-interface_native0.5_3-0.5.12.jar
93d310e6cfa45f65e4f099c5d3369879f6b83ad12db2c8bd219df5b961aefb1d org/scala-native/test-interface-sbt-defs_native0.5_3/0.5.12/test-interface-sbt-defs_native0.5_3-0.5.12.jar
b844bf6fb3080c73df6b9c523b7a69b9ef4a980bb15e5c37c35443d1d0b0e0cd org/scala-lang/scala-library/3.9.0/scala-library-3.9.0.jar
6a1405c0b617e51f02a22ff63d6df1e572ab49c158e2aa9bccd0327d1a4ec1cc org/scala-lang/scala-library/3.9.0/scala-library-3.9.0-sources.jar
c79eb3cecabac4b6a04ea38c97049f655ab717ee6a8a0dfdae93e52203b95756 org/scala-js/scalajs-javalib/1.23.0/scalajs-javalib-1.23.0.jar
1a455701f5683d3bf7c509ebd80bc8f08f882fe478a9be1a87d6b65dea0642c2 org/scala-js/scalajs-scalalib_2.13/3.9.0/scalajs-scalalib_2.13-3.9.0.jar
1af50dc3a89e8b6d564a0bf87f65bcecbb6547a64bf2df4eb6713d43bef38482 org/scala-js/scalajs-library_2.13/1.23.0/scalajs-library_2.13-1.23.0.jar
04a107dae523ef0d8924c6769bd34b6a0f97433c7b586925b7475c60b104d720 org/scala-js/scalajs-junit-test-runtime_2.13/1.23.0/scalajs-junit-test-runtime_2.13-1.23.0.jar
47734f950e92ccfb51ec6383ff7e86e8b24a0be290d1e7c244ea0ef1693c2b36 org/scala-js/scalajs-test-interface_2.13/1.23.0/scalajs-test-interface_2.13-1.23.0.jar
aedc43bf2c51e66bc6c6ff2bd5ab0a7829788b6b601ca7271b0cf79cf5fb9caf org/scala-js/scalajs-javalib/1.22.0/scalajs-javalib-1.22.0.jar
b2d2299545962a3b8ae9e9e04dcc2a158a6ee3fbae9117ef3348a118a5192ede org/scala-js/scalajs-library_2.13/1.22.0/scalajs-library_2.13-1.22.0.jar
EOF
