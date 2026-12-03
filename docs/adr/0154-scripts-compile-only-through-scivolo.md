# ADR 0154 — Scripts compile only through Scivolo

Status: accepted

## Context
Scripts Scivolo refused went to scala-cli, announced on stderr (ADR 0021, replaced by this one).
The frontend has outgrown that: the fallback hid our errors, cached another compiler's result and
made scala-cli a dependency.

## Decision
- A script is compiled by Scivolo or fails with its error or refusal and exit code 1. Coursier and
  the Scala.js linker are the only external Scala tools; `javac`, `cc` and an installed JDK are
  not Scala tools and stay. scala-cli and scalac are oracles of tests and recipes.
- A `.sc` script is wrapped as scala-cli's `ClassCodeWrapper` does, because programs see the
  wrapper: class names, `args`, `scriptPath`, initialization order.
- The wrapper's lines count nowhere: the lines of messages, stack traces and macro positions
  are the file's.
- A directive that is not supported is refused rather than ignored.

## Alternatives
- Keeping scala-cli behind a switch: a second compiler to test, for scripts that then run on
  one machine and not on another.
- An object as wrapper (scala-cli's `ObjectCodeWrapper`): `@main` and value classes would work,
  but threads that use the script's members wait for the object's initialization.
- The wrapper in front of the first line: that line's columns shift.

## Consequences
- The first run of a script needs no JVM.
- Every gap of the frontend is an error the user sees.
- Every rebuild of `scivolo` invalidates all compiled scripts (`crates/scivolo/build.rs`).
