# Tested projects

Open-source Scala 3 projects built with Scivolo's sbt plugin (`sbt-plugin/`), main and test sources
compiled by Scivolo and their own test suites run: on the JVM, Scala.js modules under node, Scala Native
modules as executables. `just projects [NAME…]` clones, patches, builds and tests them and compares with
the recorded results; `--dotty` does the same with dotty.

Before each release every project is tested again with the release's compiler (CI job `projects:linux`);
one that got worse blocks the release.

<!-- projects -->
<!-- /projects -->

The versions link to a directory with the project's data:

- `project.toml`: repository, tag and commit, the sbt projects tested, the JDK and services needed.
- `*.patch`: changes to the project, each with its reason.
- `expected.tsv` and `dotty.tsv`: the results with our compilers and with dotty. State `refused` is a
  module whose main sources do not compile or that depends on one, `tests refused` one whose tests do not.
