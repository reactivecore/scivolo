# ADR 0146 — JVM compiles read no Scala Native jar

Status: accepted · Date: 2026-11-25

## Context
On the JVM the typer sees the JDK through Scala Native's javalib TASTy and the JDK declarations
(ADR 0072), both checked in, and the JDK's class files give what they lack (ADR 0107). javalib is
compiled against nativelib, and its TASTy refers to it:
- `java.lang.Object` and `java.lang.Class` are nativelib's `scala.scalanative.runtime._Object`
  and `_Class`, entered under their JDK names;
- `java.lang.Throwable` extends nativelib's `scala.scalanative.runtime.Throwable`.

dotty reads the JDK from its class files and gives `Object` its members itself
(`Definitions.ObjectClass`, `ObjectMethods`).

## Decision
- A JVM compile (`scivolo-jvm`) reads no Scala Native jar: no nativelib, clib or posixlib.
- Without nativelib:
  - `Object` is the universe's stand-in with dotty's members: its constructor, `finalize`,
    `notify`, `notifyAll` and the `wait`s beside `any_members`';
  - `Class` comes from its JDK class file (ADR 0107); without a readable JDK, the reader's table
    of ADR 0106 knows it with its type parameter and no member;
  - a parent of javalib's TASTy naming a nativelib class the universe lacks stands for the JDK
    class file's parent: `Throwable` extends `Object`; its stack trace methods come from its
    class file. The other nativelib parents are those of javalib's own thread classes
    (`java.lang.VirtualThread`, `java.lang.impl.PosixThread`, …), which the JDK does not have;
    they stay unresolved.
- A program that uses `scala.scalanative` is refused on the JVM, as dotty rejects it.
- **Not taken:**
  - nativelib's TASTy beside javalib's: the bootstrap needs a Scala Native jar;
  - the JDK typed from its class files alone, without javalib's TASTy, as dotty does: 284 of
    the 498 programs of `tests/programs` and `tests/jvm` are refused, against 28.

## Consequences
- The bootstrap (`examples/bootstrap-scala-compiler`) needs no Scala Native jar. A macro call
  still needs them: the VM runs Scala Native's NIR, and the macro implementations read from TASTy
  are lowered against nativelib's TASTy.
- Without a readable JDK, `Class`'s and `Throwable`'s members javalib does not declare are refused
  as other JDK members are (ADR 0106).
- Typing the JDK from its class files on the JVM would also drop javalib's TASTy.
