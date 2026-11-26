# ADR 0132 — sbt runs Scivolo through a Zinc compiler bridge

Status: accepted · Date: 2026-11-25 · Changed: 2026-11-25 (#344, the API test discovery reads),
2026-11-26 (#345, API hashes and dependencies)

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
  problems, dependencies, used names and the API of classes that are not local, and hands them
  to Zinc. It compiles the sources Zinc passes, against the classes of the others in the output
  directory.
- The API holds what test discovery reads (`xsbt.api.Discovery`) and, instead of the full API of
  dotty's `ExtractAPI`, Scivolo's hashes of it: of the shell, per member name and scope, of a
  trait's private fields, and whether a class declares a macro. The bridge places each where
  Zinc's `HashAPI` and `NameHashing` read it, so Zinc invalidates as for dotty's API.
- The plugin adds the option `--scivolo-stamp`, a hash of the distribution; a changed option
  makes Zinc drop its previous analysis and compile all sources anew.

Alternatives: the full API as Zinc's `xsbti.api` trees (large; Zinc compares only their hashes);
all sources on every change (simple, but a full recompile of a whole application takes seconds);
replacing the `compile` task (breaks Zinc's analysis that `run`, Play, test discovery and
downstream projects read); Scivolo in-process (needs a JNI library per platform).

## Consequences
- A Scivolo refusal fails the compile; there is no fallback to dotty.
- Zinc's API diff (`apiDebug`) shows hashes, not signatures.
