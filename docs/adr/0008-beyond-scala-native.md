# ADR 0008 — JDK behaviour where Scala Native falls short

Status: accepted · Date: 2026-09-28 · Amended 2026-09-29: implemented in the overlay (ADR 0009);
lambda bridges and `getInterfaces` added · Amended 2026-10-31: `Class.getCanonicalName` ·
Amended 2026-12-16: native executables get the overlay methods too · Amended 2026-12-23: JDK
classes javalib lacks that the OS backs (`SecureRandom`)

## Context
Scala Native's javalib stubs or leaves out some JDK methods; its test suite sometimes asserts the
stub (`ThreadTest.currentThreadGetStackTrace` expects an empty trace). The frames and the
collector's figures they need are at hand, in the VM and in a native binary. Scripts written
against the JDK expect its behaviour.

## Decision
- Where the VM can give JDK behaviour cheaply and a script would notice the difference, it
  overrides or adds the javalib method, in the library overlay (ADR 0009), which native
  executables get too:
  - `Thread.getStackTrace` of the current thread lists its frames as the JDK does, starting
    with `Thread.getStackTrace` itself; other threads keep javalib's empty array.
  - `Runtime.totalMemory` and `maxMemory` report the collector's heap size and limit;
    `freeMemory` reports 0, as the collector does not report live bytes.
  - `Class.getCanonicalName`, which javalib leaves out, is read off the binary name: each `$`
    before a member's name becomes `.`, a module class keeps its final `$`; `null` when a
    segment is empty or starts with a digit (a local or anonymous class), as the JDK gives
    for these. Names with `$` of their own (`$plus`) differ from the JDK's.
- A JDK class javalib lacks is added, as a whole class of the overlay with its declaration in
  `libs/jdk-stubs/JdkClasses.scala`, where the OS backs it on macOS and Linux:
  - `java.security.SecureRandom` reads `/dev/urandom`, as the JDK's default `NativePRNG`, for
    each algorithm `getInstance` accepts (`NativePRNG*`, `SHA1PRNG`, `DRBG`), with the JDK's
    `toString` per algorithm; a seed adds nothing to its bytes. Seeding a `SHA1PRNG` before its
    first use (but with `setSeed(0L)`, which the JDK ignores), whose JDK output repeats for a
    seed, throws `UnsupportedOperationException`. `UUID.randomUUID` works through it.
- Where Scala Native's compiler or linker produces something the JVM would not, and the VM can
  correct it at run time:
  - a virtual call of a method a class lacks calls a bridge the VM synthesizes as NIR, as the
    JVM's lambda factory adds bridges (`interp/bridge/`): among the class's methods of that
    name and arity whose argument and result types convert by boxing, unboxing, a cast or
    `unit`, the one needing fewest boxing conversions, called virtually; none if two tie.
    Unboxing `null` gives zero, as Scala's `BoxesRunTime` does. Scala Native's lambda classes
    do not cast their `Object` parameters, so an argument of the wrong type fails in the
    lambda's body, not with the JVM's `ClassCastException`;
  - `Class.getInterfaces` lists the direct interfaces in declaration order, without those the
    superclass or another direct interface extends, as Scala's JVM backend emits them.
- A Scala Native test that asserts the stub then fails; it is listed as a known difference.

## Consequences
- Four more of dotty's `tests/run` pass (`i3006`, `i3006b`, `i2738`, `t8199`) and two that
  used `Runtime.totalMemory` (`t2849`, `t7336`); `ThreadTest.currentThreadGetStackTrace` fails.
  With bridges and `getInterfaces`, `i24573` and `redundantParents` pass: every dotty test that
  fails in the VM fails in Scala Native too. With `getCanonicalName`, run-macros
  `inline-case-objects` passes, whose macro calls it as dotty runs it on the JVM.
- Each further case is judged the same way: a cheap override with visible benefit.
