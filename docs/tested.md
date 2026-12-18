# Tested projects

Open-source Scala 3 projects built with Scivolo's sbt plugin (`sbt-plugin/`), Compile and Test
compiled by Scivolo, their own test suites run on the JVM, their Scala.js modules' under node. Not
part of the build or `ci`: tried by hand in a clone (`just sbt-try DIR clean test`).

Before each release every row is tested again, at its version, with the release's compiler; a row
that got worse blocks the release.

| Project | Version | Compile | Test |
|---|---|---|---|
| [usql](https://github.com/nob13/usql) | 0.6.0 (`v0.6.0`) | yes; `lintCheck` (scalafmt, scalafix with SemanticDB) passes | 149 of 149 pass (ScalaTest 3.2.20), the PostgreSQL suite against PostgreSQL 15 included |
| [Kreuzberg](https://github.com/reactivecore/kreuzberg) | 0.15.1 (`v0.15.1`), JVM modules | yes, all 11 | 201 of 201 pass (ScalaTest 3.2.20): `libJVM` 47, `xmlJVM` 6, `scalatagsJVM` 12, `rpcJVM` 8, `extrasJVM` 19, `miniserver` 41, `engineServer` 60, `markdown` 8; `examplesJVM/test` succeeds |
| [Kreuzberg](https://github.com/reactivecore/kreuzberg) | 0.15.1 (`v0.15.1`), Scala.js modules (Scala.js 1.22.0) | yes, all 8; `examplesJS/fastLinkJS` links | 48 of 48 pass (ScalaTest 3.2.20): `libJS` 15, `xmlJS` 4, `scalatagsJS` 9, `extrasJS` 19, `engineNaive` 1; `examplesJS/test` succeeds |
| [Ox](https://github.com/softwaremill/ox) | 1.1.1 (`v1.1.1`), `core`; dotty 3.9.0: 960 of 960 pass | yes | `core/test` compiles; 960 of 960 succeeded, 7 ignored (ScalaTest 3.2.20), the same as dotty |
| [Ox](https://github.com/softwaremill/ox) | 1.1.1 (`v1.1.1`), its own sbt build: `core`, `cron`, `otel-tracing` | yes | `core` 960 of 960, `cron` 3 of 3, `otel-tracing` 30 of 30 pass (ScalaTest 3.2.20), the same as dotty |
| [sttp client4](https://github.com/softwaremill/sttp) | 4.1.4 (`v4.1.4`), `core`; dotty 3.9.0: 706 of 706 pass | yes | 706 of 706 pass (ScalaTest 3.2.20) |
| [Tapir](https://github.com/softwaremill/tapir) | 1.14.2 (`v1.14.2`), `core`; dotty 3.9.0: 369 of 369 pass | yes | 369 of 369 pass (ScalaTest 3.2.18), the same as dotty |
| [Tapir](https://github.com/softwaremill/tapir) | 1.14.2 (`v1.14.2`), all Scala 3 JVM modules | 143 of the 147 compile units sbt schedules; refused: `iron` tests (#1096), `zioOpenTelemetry` and `zioHttpServer` tests (izumi-reflect, #1103), `vertxServerZio` tests (#225) | `serverCore` 45 of 45, `apispecDocs` 17 of 17, `testing` 33 of 33, `refined` 26 of 26, `nettyServer` 333 of 333 pass; `picklerJson` 65 of 66, the failing one of `SchemaDerivationTest` passes with dotty (ScalaTest 3.2.18) |
| [Play JSON](https://github.com/playframework/play-json) | 3.0.6 (`3.0.6`), `play-jsonJVM`; dotty 3.9.0: 593 of 596 pass | yes, with `play-functionalJVM` | 593 of 596 pass (ScalaTest 3.2.18, specs2 4.20.9), the same as dotty: the 3 failing are `QuotesSpec`'s, which fail with dotty too |
| [Pekko](https://github.com/apache/pekko) | 2.0.0-RC1 (1.7.1 does not compile with dotty 3.9.0) | `actor`, `testkit`, `slf4j`, `actor-typed`, `actor-testkit-typed`, `stream`; `remote` refused in the order sbt passes its files, by dotty too (#224) | `actor-tests`, `org.apache.pekko.actor.*`: 602 of 602; `actor-typed-tests`, `typed.scaladsl.*`: 149 of 149 pass, the same as dotty; `stream-tests` not run, as it needs `remote` |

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
