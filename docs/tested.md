# Tested projects

Open-source Scala 3 projects built with Scivolo's sbt plugin (`sbt-plugin/`), Compile and Test
compiled by Scivolo, their own test suites run on the JVM, their Scala.js modules' under node. Not
part of the build or `ci`: tried by hand in a clone (`just sbt-try DIR clean test`).

| Project | Version | Compile | Test |
|---|---|---|---|
| [usql](https://github.com/nob13/usql) | 0.6.0 (`v0.6.0`) | yes | 149 of 149 pass (ScalaTest 3.2.20), the PostgreSQL suite against PostgreSQL 15 included |
| [Kreuzberg](https://github.com/reactivecore/kreuzberg) | 0.15-SNAPSHOT (`dc966e7`), JVM modules | yes, all 11 | 201 of 201 pass (ScalaTest 3.2.20) |
| [Kreuzberg](https://github.com/reactivecore/kreuzberg) | 0.15-SNAPSHOT (`dc966e7`), Scala.js modules (Scala.js 1.22.0) | yes, all 8; `examplesJS/fastLinkJS` links | 48 of 48 pass (ScalaTest 3.2.20) |
| [Ox](https://github.com/softwaremill/ox) | 1.1.1 (`v1.1.1`), `core`; dotty 3.9.0: 960 of 960 pass | yes | does not compile: refused at `AppErrorTest.scala` (CanEqual search, #509); more in #512 |
| [Play JSON](https://github.com/playframework/play-json) | 3.0.6 (`3.0.6`), `play-jsonJVM`; dotty 3.9.0: 593 of 596 pass | yes, with `play-functionalJVM` | does not compile: refused at `JsonSharedSpec.scala` (`no implicit argument`, without a position), `MacroSpec.scala:491` (`Symbol.noSymbol`), `JsonExtensionSpec.scala:208` (implicit scope with an inner companion), `TestMacros.scala` (member of an enclosing instance) |

Changes in the clones:

- Ox: sbt 2.0.12 → 1.12.15 (the plugin is sbt 1.x); `build.sbt` holds only `core` with its dependencies and
  options.
- Play JSON: `scalaVersion` 3.9.0 (was 2.13.16; `Scala3` was 3.3.3).
