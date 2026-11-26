# ADR 0132 — sbt runs Scivolo through a Zinc compiler bridge without dependency extraction

Status: accepted · Date: 2026-11-25 · Changed: 2026-11-25 (#344, the API test discovery reads)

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
  problems and the API of classes that are not local, and hands them to Zinc.
- For the test sources, the API holds what test discovery reads (`xsbt.api.Discovery`): kind,
  access, base classes, annotations, and the methods that carry annotations or are a `main`,
  not the full API of dotty's `ExtractAPI`. The main sources' classes go to Zinc as local
  classes. No dependencies are reported. The bridge compiles all sources of the
  configuration, which the plugin lists, also when Zinc passes only some.
- Instead the plugin adds the option `--scivolo-stamp`, a hash of the sources, the dependency
  class path and `scivolo-jvm`. A changed option makes Zinc drop its previous analysis and
  compile all sources anew, so any change recompiles everything.

Alternatives: the full API and dependency extraction (Zinc's `ExtractAPI` and
`ExtractDependencies`; large, and a full recompile of a whole application takes seconds, #345);
replacing the `compile` task (breaks Zinc's analysis that `run`, Play, test discovery and
downstream projects read); Scivolo in-process (needs a JNI library per platform).

## Consequences
- No incremental compilation: every change compiles all sources of the configuration (#345).
- A Scivolo refusal fails the compile; there is no fallback to dotty.
- Code that dotty compiles against Scivolo's classes, as a subproject without the plugin, is not
  recompiled when they change: Zinc gets neither their API nor their dependencies.
