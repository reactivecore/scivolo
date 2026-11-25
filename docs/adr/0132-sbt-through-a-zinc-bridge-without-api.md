# ADR 0132 — sbt runs Scivolo through a Zinc compiler bridge without API extraction

Status: accepted · Date: 2026-11-25

## Context
sbt compiles Scala through Zinc, which loads a compiler bridge (`xsbti.compile.CompilerInterface2`)
and expects it to report, per source, the classes, their API and the dependencies; Zinc's
incremental compilation decides from those what to recompile. Scivolo is a native program, and
its frontend extracts no Zinc API (#169).

## Decision
- The sbt plugin (`sbt-plugin/`, `ScivoloPlugin`) replaces the Scala compiler of
  `Compile / compile` with its own bridge, a Java jar without Scala dependency
  (`scivolo-sbt-bridge`); `Test` stays with dotty, which reads Scivolo's TASTy.
- The bridge runs the distribution's `scivolo-jvm` as a process with `--no-javac` (Zinc runs
  javac afterwards) and `--report`, a line-based file of the classes, main classes and
  positioned problems, and hands them to Zinc.
- Every class goes to Zinc as a local class: no API, no dependencies. The bridge compiles all
  main sources, which the plugin lists, also when Zinc passes only some.
- Instead the plugin adds the option `--scivolo-stamp`, a hash of the main sources, the
  dependency class path and `scivolo-jvm`. A changed option makes Zinc drop its previous analysis
  and compile all main sources anew, so any change recompiles everything.

Alternatives: API and dependency extraction in the frontend (Zinc's `ExtractAPI` and
`ExtractDependencies`; large, and a full recompile of a whole application takes seconds);
replacing the `compile` task (breaks Zinc's analysis that `run`, Play and downstream projects
read); Scivolo in-process (needs a JNI library per platform).

## Consequences
- No incremental compilation: every change compiles all main sources.
- `Test` cannot run on Scivolo: test discovery reads the API Zinc did not get.
- A Scivolo refusal fails the compile; a fallback to dotty is a later step.
