# ADR 0146 — JVM compiles read nativelib's TASTy, which javalib's builds on

Status: accepted · Date: 2026-11-25

## Context
On the JVM the typer sees the JDK through Scala Native's javalib TASTy and the JDK declarations
(ADR 0072), and the JDK's class files give what they lack (ADR 0107). javalib is compiled against
nativelib, and its TASTy refers to it:
- `java.lang.Object` and `java.lang.Class` are nativelib's `scala.scalanative.runtime._Object`
  and `_Class`, entered under their JDK names;
- `java.lang.Throwable` extends nativelib's `scala.scalanative.runtime.Throwable`.

dotty reads the JDK from its class files and defines `Object` itself (`Definitions.ObjectClass`).
`scivolo-jvm` read nativelib's, clib's and posixlib's TASTy. Without nativelib's, `Object` is the
universe's stand-in, which has no constructor, so the library build is refused at its first
class body (`object Array`).

## Decision
- A JVM compile (`scivolo-jvm`) reads nativelib's TASTy beside javalib's and the JDK declarations.
- It reads neither clib's nor posixlib's: javalib's API does not refer to them. A program that
  uses `scala.scalanative.libc` or `scala.scalanative.posix` is refused on the JVM, as by dotty.
- **Not taken:**
  - nativelib left out, with dotty's members for the stand-in `Object`: `Throwable` then has no
    parent class and is not an `Object`; `Class` comes from its class file, and
    `classOf[E].getEnumConstants` loses dotty's `checkcast` or is refused;
  - the JDK typed from its class files alone, without javalib's TASTy, as dotty does: 284 of
    the 498 programs of `tests/programs` and `tests/jvm` are refused, against 28 today.

## Consequences
- The bootstrap (`examples/bootstrap-scala-compiler`) reads Scala Native's javalib and nativelib
  TASTy, and their NIR when a macro is called; clib and posixlib are not needed.
- Typing the JDK from its class files on the JVM would remove both javalib's and nativelib's
  TASTy from JVM compiles.
