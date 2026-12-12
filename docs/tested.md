# Tested projects

Open-source Scala 3 projects built with Scivolo's sbt plugin (`sbt-plugin/`), Compile and Test
compiled by Scivolo, their own test suites run on the JVM, their Scala.js modules' under node. Not
part of the build or `ci`: tried by hand in a clone (`just sbt-try DIR clean test`).

| Project | Version | Compile | Test |
|---|---|---|---|
| [usql](https://github.com/nob13/usql) | 0.6.0 (`v0.6.0`) | yes; `lintCheck` (scalafmt, scalafix with SemanticDB) passes | 149 of 149 pass (ScalaTest 3.2.20), the PostgreSQL suite against PostgreSQL 15 included |
| [Kreuzberg](https://github.com/reactivecore/kreuzberg) | 0.15.1 (`v0.15.1`), JVM modules | yes, all 11 | 201 of 201 pass (ScalaTest 3.2.20): `libJVM` 47, `xmlJVM` 6, `scalatagsJVM` 12, `rpcJVM` 8, `extrasJVM` 19, `miniserver` 41, `engineServer` 60, `markdown` 8; `examplesJVM/test` succeeds |
| [Kreuzberg](https://github.com/reactivecore/kreuzberg) | 0.15.1 (`v0.15.1`), Scala.js modules (Scala.js 1.22.0) | yes, all 8; `examplesJS/fastLinkJS` links | 48 of 48 pass (ScalaTest 3.2.20): `libJS` 15, `xmlJS` 4, `scalatagsJS` 9, `extrasJS` 19, `engineNaive` 1; `examplesJS/test` succeeds |
| [Ox](https://github.com/softwaremill/ox) | 1.1.1 (`v1.1.1`), `core`; dotty 3.9.0: 960 of 960 pass | yes | `core/test` compiles; 960 of 960 succeeded, 7 ignored (ScalaTest 3.2.20), the same as dotty |
| [sttp client4](https://github.com/softwaremill/sttp) | 4.1.4 (`v4.1.4`), `core`; dotty 3.9.0: 706 of 706 pass | yes | 706 of 706 pass (ScalaTest 3.2.20) |
| [Tapir](https://github.com/softwaremill/tapir) | 1.14.2 (`v1.14.2`), `core`; dotty 3.9.0: 369 of 369 pass | yes | does not compile: refused in the lowering, local functions using two enclosing instances (the inlined `SchemaMagnoliaDerivation.productSchemaType`, #835); behind it a reference to `valuesVector` of a Tapir macro read from TASTy (#836) |
| [Play JSON](https://github.com/playframework/play-json) | 3.0.6 (`3.0.6`), `play-jsonJVM`; dotty 3.9.0: 593 of 596 pass | yes, with `play-functionalJVM` | does not compile: refused at `QuotesSpec.scala:100` (missing implicit argument with a type variable, without a position, #604), and so `MacroScala3Spec.scala:23` (`BigFat` of `QuotesSpec.scala`); without that refusal, a second macro VM (#889) |

Changes in the clones:

- Ox: sbt 2.0.12 → 1.12.15; `build.sbt` holds only `core` with its dependencies and options. With its own
  sbt 2.0.12 build and `core` enabling the plugin, `core` compiles; its tests are refused under
  `-Wnonunit-statement` (#658).
- sttp client4: sbt 2.0.12 → 1.12.15; `build.sbt` holds only `core` with its dependencies and options, and
  the Scala 2.13 test server its tests start.
- Tapir: its own sbt 2.1.0 build, tried with the plugin on `core`'s Scala 3 JVM row only, before the
  plugin turned itself on for all Scala 3.9 projects. With sbt 1.12.15, `build.sbt` holds only `core` with its dependencies and options, and
  `-Xkind-projector`, which its sbt plugins add.
- Play JSON: `scalaVersion` 3.9.0 (was 2.13.16; `Scala3` was 3.3.3).
