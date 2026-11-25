# Bootstrapping Scala 3 with scivolo-jvm

`bootstrap.py` builds the Scala 3.9.0 standard library and compiler from their sources with
`scivolo-jvm`, then compiles and runs hello world with the new compiler. No Scala jar, sbt,
scala-cli or coursier is involved: the sources come from GitHub tags, the compiler's three Java
dependencies (`scala-asm`, sbt's `compiler-interface` and `util-interface`) from Maven Central,
each pinned by its SHA-256.

## Prerequisites

- `scivolo-jvm` from a scivolo distribution, on the `PATH` or passed with `--scivolo-jvm PATH`
  (or `SCIVOLO_JVM`);
- a JDK 17 or newer (`java`, `javac`);
- Python 3.9 or newer;
- network access to github.com and repo1.maven.org.

## Run

```sh
python3 bootstrap.py --scivolo-jvm ~/scivolo/bin/scivolo-jvm --work /tmp/scala3-bootstrap
```

Stages, each timed:

1. **fetch**: the `3.9.0` tag of scala/scala3 and the `v1.22.0` tag of scala-js/scala-js (the
   compiler embeds Scala.js's IR, package `org.scalajs.ir` renamed to `dotty.tools.sjs.ir`), and
   the Java jars; downloads are kept in `WORK/downloads`.
2. **library**: `library/src` (Scala and Java) in one `scivolo-jvm --scalalib` run.
3. **tasty-core**: `tasty/src`, typed against the library of stage 2.
4. **scala3-interfaces**: `interfaces/src` with `javac`.
5. **compiler**: `compiler/src` and the Scala.js IR in one run, its Java files with `javac`.
6. **hello world**: `java -cp … dotty.tools.dotc.Main` compiles `hello.scala`, `java` runs it.

With `--stage2`, the new compiler compiles the library's sources once more.

The jars land in `WORK/jars`: `scala-library-3.9.0.jar`, `tasty-core_3-3.9.0.jar`,
`scala3-interfaces-3.9.0.jar` and `scala3-compiler_3-3.9.0.jar`, with the `library.properties`
and `compiler.properties` that scala3's build generates.

`scivolo-jvm` types the library's sources against the library TASTy it comes with, as scala3's
build types them against its reference compiler's; the later stages are typed against the
library built in stage 2 (`WORK/libs`, beside the jars of `$SCIVOLO_LIBS` if set).

## Differences from the published jars

- The library lacks the Scala 2.13 class files scala3's build copies from Scala 2's jar (the
  `@specialized` subclasses such as `Tuple2$mcII$sp`); dotty does not generate them. Code
  compiled against this library, the compiler included, creates plain `Tuple2`s instead, as
  dotty does when these classes are missing.
- The classes scala3's build takes from Scala 2.13 in place of its own (`Tuple2`, `Range`,
  `ArrayOps`, `MurmurHash3`, …) are compiled from their Scala 3 sources.
- No optimizer: scala3's build compiles the library with `-opt -opt-inline:**,!java.**`.
