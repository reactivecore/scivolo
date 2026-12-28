# ADR 0196 — Without a JDK, `-java-output-version` hides newer API by a table

Status: accepted · Date: 2026-12-27

## Context
Under `-java-output-version N` (`-release:N`) dotty reads the JDK's classes as of Java N, on every
platform: `Math.clamp` under 17 is "not a member" (E008) also for Scala.js and Scala Native. The JVM
and Scala.js backends read a JDK (ADR 0106, 0107) and can take `lib/ct.sym` of release N.
`scivolo` and `scivolo-aot` type against javalib and need no JDK.

## Decision
- A table (`NEWER_API`, `NEWER_PARENTS`) lists what javalib has and Java 17 lacks, with the first
  release that has it; under release N the declarations of a later one are not found, and
  `ExecutorService` is no `AutoCloseable` before 19.
- A test computes the table from javalib and the `lib/ct.sym` of the JDK it runs on, so that a new
  javalib with newer API fails it.
- Classes keep a base class of a later release (`ArrayList` its `SequencedCollection`), as on the JVM.

## Alternatives
- Read the JDK's class files on Native too: the option would need a JDK, and a program with it would
  be typed against another API than one without.
- Ignore the option: accepts programs that dotty refuses.

## Consequences
- Releases up to 26 are accepted whatever JDK is installed; dotty refuses one its JDK does not have.
- API of a release after that of the newest JDK the table was made with (27; releases up to 26) is not known as newer.
