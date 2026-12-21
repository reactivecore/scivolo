# ADR 0112 — On the JVM, macros run in the VM over a Scala Native build of their groups

Status: accepted · Date: 2026-11-09

## Context
Our typer expands a macro call by running the macro implementation in the VM (ADR 0029), which
needs its NIR. dotty's tests of macros compile the implementation in an earlier group; the JVM
report compiled earlier groups with scala-cli for the JVM only, so `scivolo-jvm` refused every
macro call.

## Decision
- `scivolo-jvm --macro-cp DIR` runs macro calls in a VM over the library's NIR and `DIR`'s; the
  typer still reads the TASTy of `--cp`. `--macro-cp` is optional: NIR it lacks is lowered from
  the TASTy of the `--cp` jars and class directories (ADR 0130); its NIR is preferred,
  except for classes an earlier run of the same compile has recompiled.
- `scripts/dotty_jvm.py` compiles the earlier groups of a test for the JVM only (class files and
  TASTy, the typer's classpath and the run's); their macros run on the NIR lowered from that
  TASTy (ADR 0130).
- A last group with macro definitions the typer refuses is split as `scripts/dotty-lower.py`
  splits it: the files that mention `scala.quoted` first, as dotty suspends their callers.
- `just programs-jvm` runs `tests/programs` on the JVM against their `.check` files.

## Consequences
- With `--macro-cp`, the typer sees the JVM build's TASTy while the macro runs from the Scala
  Native build's NIR; both come from scala-cli 3.9.0 of the same sources, and their TASTy agree
  as dotty's `TastyPrinter` shows it (`scripts/jvm-tasty.py` on `quotes-reflection`'s two builds).
- Each test is compiled from the directory that holds `tests/`, so `SourceFile` annotations
  and positions name `tests/…` as dotty's runner does.
- A macro that reflects on the platform (`System.getProperty`, class names) sees Scala Native.
