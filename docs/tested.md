# Tested projects

Open-source Scala 3 projects built with Scivolo's sbt plugin (`sbt-plugin/`), main and test sources
compiled by Scivolo and their own test suites run: on the JVM, Scala.js modules under node, Scala Native
modules as executables. `just projects [NAME…]` clones, patches, builds and tests them and compares with
the recorded results; `--dotty` does the same with dotty.

Before each release every project is tested again with the release's compiler (CI job `projects:linux`,
one job per project, with the distribution and the plugin of job `projects-dist:linux`); one that got
worse blocks the release. The tests of a project may take 10 minutes in its job; a project whose tests
take longer is compile-only: CI compiles its main and test sources and compares the states of its
modules, and its tests ("not in CI" below) run by hand before a release, `just projects --tests NAME`.

At a release the CPU instructions of its compiler, as `instructions:linux` prints them, become both
values of each row of `tests/instructions.tsv` ([performance.md](performance.md#compiler-instructions)).

<!-- projects -->
| Project | Version | Modules compiled | Tests passing | Modules compiled, dotty | Tests passing, dotty |
|---|---|---:|---:|---:|---:|
| [Cats](https://github.com/typelevel/cats) | [v2.13.0](../tests/projects/cats) | 11 of 11 | 17989 of 17989 | 11 of 11 | 17989 of 17989 |
| [Cats Effect](https://github.com/typelevel/cats-effect) | [v3.7.1](../tests/projects/cats-effect) | 7 of 7 | 4688 of 4688, not in CI | 7 of 7 | 4688 of 4688 |
| [Chimney](https://github.com/scalalandio/chimney) | [2.1.3](../tests/projects/chimney) | 0 of 7 | 1613 of 1613 | 7 of 7 | 1686 of 1686 |
| [circe](https://github.com/circe/circe) | [v0.14.17](../tests/projects/circe) | 14 of 14 | 2161 of 2161 | 14 of 14 | 2161 of 2161 |
| [doobie](https://github.com/typelevel/doobie) | [v1.0.0-RC14](../tests/projects/doobie) | 2 of 2 | 318 of 320 | 2 of 2 | 320 of 320 |
| [fs2](https://github.com/typelevel/fs2) | [v3.16.0](../tests/projects/fs2) | 6 of 6 | 2342 of 2342, not in CI | 6 of 6 | 2342 of 2342 |
| [jsoniter-scala](https://github.com/plokhotnyuk/jsoniter-scala) | [v2.45.0](../tests/projects/jsoniter-scala) | 3 of 3 | 843 of 843 | 3 of 3 | 843 of 843 |
| [Kreuzberg](https://github.com/reactivecore/kreuzberg) | [v0.15.1](../tests/projects/kreuzberg) | 19 of 19 | 249 of 249 | 19 of 19 | 249 of 249 |
| [Monocle](https://github.com/optics-dev/Monocle) | [v3.3.0](../tests/projects/monocle) | 7 of 7 | 1905 of 1905 | 7 of 7 | 1905 of 1905 |
| [native-io](https://github.com/reactivecore/native-io) | [v0.1.0](../tests/projects/native-io) | 14 of 14 | 1016 of 1016 | 14 of 14 | 1016 of 1016 |
| [Ox](https://github.com/softwaremill/ox) | [v1.1.1](../tests/projects/ox) | 8 of 8 | 1029 of 1029 | 8 of 8 | 1029 of 1029 |
| [Pekko](https://github.com/apache/pekko) | [v2.0.0-RC1](../tests/projects/pekko) | 9 of 9 | 1794 of 1795, not in CI | 9 of 9 | 1794 of 1795 |
| [Play JSON](https://github.com/playframework/play-json) | [3.0.6](../tests/projects/play-json) | 2 of 2 | 593 of 596 | 2 of 2 | 593 of 596 |
| [ScalaCheck](https://github.com/typelevel/scalacheck) | [v1.20.0](../tests/projects/scalacheck) | 2 of 2 | 544 of 544 | 2 of 2 | 544 of 544 |
| [scodec](https://github.com/scodec/scodec) | [v2.3.3](../tests/projects/scodec) | 3 of 3 | 362 of 362 | 3 of 3 | 362 of 362 |
| [scopt](https://github.com/scopt/scopt) | [v4.2.0](../tests/projects/scopt) | 3 of 3 | 347 of 347 | 3 of 3 | 347 of 347 |
| [sttp client4](https://github.com/softwaremill/sttp) | [v4.1.4](../tests/projects/sttp) | 1 of 1 | 706 of 706 | 1 of 1 | 706 of 706 |
| [Tapir](https://github.com/softwaremill/tapir) | [v1.14.2](../tests/projects/tapir) | 85 of 85 | 7513 of 7513, not in CI | 85 of 85 | 7513 of 7513 |
| [usql](https://github.com/reactivecore/usql) | [v0.6.0](../tests/projects/usql) | 1 of 1 | 149 of 149 | 1 of 1 | 149 of 149 |
| [ZIO](https://github.com/zio/zio) | [v2.1.28](../tests/projects/zio) | 19 of 19 | 5318 of 5318 | 19 of 19 | 5306 of 5306 |
<!-- /projects -->

Cats Effect: under load the tests of `lawsJVM` take most of the 20 minutes one sbt command may run (1116 s,
#1327); beyond them the module is recorded as `tests aborted`.

The versions link to a directory with the project's data:

- `project.toml`: repository, tag and commit, the sbt projects tested, the JDK and services needed;
  `compile-only = true` makes the project compile-only; `may-skip` names the tests the project itself
  skips on some machines.
- `*.patch`: changes to the project, each with its reason.
- `expected.tsv` and `dotty.tsv`: the results with our compilers and with dotty. State `refused` is a
  module whose main sources do not compile or that depends on one, `tests refused` one whose tests do not,
  `tests aborted` one whose tests did not end, also not when run again,
  `other compiler` one of which the plugin left a part to dotty.
