# ADR 0132 — sbt runs Scivolo through a Zinc compiler bridge

Status: accepted · Date: 2026-11-25 · Changed: 2026-11-25 (#344, the API test discovery reads),
2026-11-26 (#345, incremental compilation: ADR 0148), 2026-12-11 (#851, on by itself)

## Context
sbt compiles Scala through Zinc, which loads a compiler bridge (`xsbti.compile.CompilerInterface2`)
and expects it to report, per source, the classes, their API and the dependencies; Zinc's
incremental compilation decides from those what to recompile, and sbt's test discovery reads the
API. Scivolo is a native program (#169).

## Decision
- The sbt plugin (`sbt-plugin/`, `ScivoloPlugin`) replaces the Scala compiler of
  `Compile / compile` and `Test / compile` with its own bridge,
  a Java jar without Scala dependency (`scivolo-sbt-bridge`).
- The bridge runs the distribution's `scivolo-jvm` as a process with `--no-javac` (Zinc runs
  javac afterwards) and `--report`, a line-based file of the classes, main classes, positioned
  problems, the API and the dependencies, and hands them to Zinc.
- The API holds what test discovery reads (`xsbt.api.Discovery`): kind, access, base classes,
  annotations, and the methods that carry annotations or are a `main`; what incremental
  compilation needs of the rest is ADR 0148's.
- The plugin adds the option `--scivolo-stamp`, a hash of the distribution: a new Scivolo makes
  Zinc drop its previous analysis and compile all sources anew.
- The plugin is on for every project of a build and compiles its Scala 3.9 projects without a
  compiler plugin (Scala Native's too); the others keep their compiler, `disablePlugins(ScivoloPlugin)`
  opts out.

Alternatives: replacing the `compile` task (breaks Zinc's analysis that `run`, Play, test
discovery and downstream projects read); Scivolo in-process (needs a JNI library per platform);
`enablePlugins(ScivoloPlugin)` per project (an edit in each project, cross project and axis row).

## Consequences
- A Scivolo refusal fails the compile; there is no fallback to dotty.
- A distribution update recompiles everything once.
