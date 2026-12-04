# Bootstrapping Scala 3 with scivolo-jvm

`bootstrap.py` builds the Scala 3.9.0 standard library and compiler from their sources with
`scivolo-jvm`, then compiles and runs hello world with the new compiler. No sbt, scala-cli,
coursier or Scala compiler is involved, and no Scala jar is downloaded: the sources come from
GitHub tags, the compiler's three Java dependencies (`scala-asm`, sbt's `compiler-interface` and
`util-interface`) from Maven Central, each pinned by its SHA-256. The library is typed from its
sources alone; the Scala Native jars `scivolo-jvm` comes with are still read, see below.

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

In a checkout of this repository, `just bootstrap [--stage2]` builds `scivolo-jvm` and runs it
with the work directory `tmp/bootstrap`.

Stages, each timed:

1. **fetch**: the `3.9.0` tag of scala/scala3 and the `v1.22.0` tag of scala-js/scala-js (the
   compiler embeds Scala.js's IR, package `org.scalajs.ir` renamed to `dotty.tools.sjs.ir`), and
   the Java jars; downloads are kept in `WORK/downloads`.
2. **library**: `library/src` (Scala and Java) in one `scivolo-jvm --scalalib` run, which reads no
   Scala library jar, as scala3's build (`-sourcepath`, no library on the classpath).
3. **tasty-core**: `tasty/src`, typed against the library of stage 2.
4. **scala3-interfaces**: `interfaces/src` with `javac`.
5. **compiler**: `compiler/src` and the Scala.js IR in one run, its Java files with `javac`.
6. **hello world**: `java -cp … dotty.tools.dotc.Main` compiles `hello.scala`, `java` runs it.

With `--stage2`, the new compiler compiles the library's sources once more and javac its Java
files, into `scala-library-stage2-3.9.0.jar`.

The jars land in `WORK/jars`: `scala-library-3.9.0.jar`, `tasty-core_3-3.9.0.jar`,
`scala3-interfaces-3.9.0.jar` and `scala3-compiler_3-3.9.0.jar`, with the `library.properties`
and `compiler.properties` that scala3's build generates and the library's `rootdoc.txt`.

## Tests

In a checkout of this repository, `just bootstrap-report [FILTER] [DIR] [STAGE]` compiles dotty's
`tests/run` (DIR `run-macros`: `tests/run-macros`) with the published compiler and with the new
jars, on the library of stage 1 or 2, runs them on `java -Xverify:all` and compares the outcomes;
the report is `tmp/bootstrap/report/DIR-STAGE/dotty-run.md`. Results (macOS, JDK 21):

| DIR | Stage | Tests | Published compiler | New jars | Differ |
|---|---|---:|---|---|---:|
| `run` | 1 | 1711 | 1618 passed, 93 skipped | 1617 passed, 1 wrong output, 93 skipped | 1 |
| `run` | 2 | 1711 | 1618 passed, 93 skipped | 1617 passed, 1 wrong output, 93 skipped | 1 |
| `run-macros` | 1 | 321 | 313 passed, 1 wrong output, 7 skipped | the same | 0 |
| `run-macros` | 2 | 321 | 313 passed, 1 wrong output, 7 skipped | the same | 0 |

The difference is `i11114`: the library built here lacks Scala 2.13's specialized classes
(`Tuple2$mcII$sp` …), which scala3's build copies into the published library, so `(1, 1)` is a
`scala.Tuple2`. With the tests compiled against the published library, all rows of `run` are equal
([docs/conformance.md](../../docs/conformance.md#jvm-the-scala-3-compiler)). `term-show` fails with
both compilers.

## The Scala jars scivolo-jvm reads

`scivolo-jvm` comes with these jars (in its distribution's `lib/`, or in `$SCIVOLO_LIBS`):

- `scala-library-3.9.0.jar`: the published library, read by no stage. The library stage types
  the library from its sources, and javac compiles its Java files against their classes; the
  later stages read the library built by the library stage in its place (`WORK/libs`, beside
  the other jars of `$SCIVOLO_LIBS` if set).
- Scala Native's `javalib` TASTy and the JDK declarations, built into `scivolo-jvm`: the JDK's
  classes as the frontend types them, the JDK's class files giving what they lack. Every stage
  reads them. No Scala Native jar is read (ADR 0146).
- Scala Native's libraries' NIR, only when a macro is called; the bootstrap calls none.

Scala.js's jars are not read: the compiler's Scala.js IR is compiled from its sources.

## Differences from the published jars

- The library lacks the Scala 2.13 class files scala3's build copies from Scala 2's jar (the
  `@specialized` subclasses such as `Tuple2$mcII$sp`); dotty does not generate them. Code
  compiled against this library, the compiler included, creates plain `Tuple2`s instead, as
  dotty does when these classes are missing.
- The classes scala3's build takes from Scala 2.13 in place of its own (`Tuple2`, `Range`,
  `ArrayOps`, `MurmurHash3`, …) are compiled from their Scala 3 sources.
- No optimizer: scala3's build compiles the library with `-opt -opt-inline:**,!java.**`.
