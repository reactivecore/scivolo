# ADR 0130 — Macro implementations without NIR are lowered from their TASTy

Status: accepted · Date: 2026-11-20 · Amends ADR 0029, ADR 0112

## Context
Macro calls run in a VM over NIR (ADR 0029). A library published for the JVM only ships class
files and TASTy, no NIR, so `scivolo-jvm` refused its macro calls unless `--macro-cp` named NIR
compiled before (ADR 0112). TASTy holds the bodies after `PostTyper`, before `Inlining`: dotty's
`-from-tasty` run compiles them again from there (`TASTYRun`, `ReadTasty`), as `FromTasty` does
(#314 step 2).

## Decision
- **On a class miss**: the VM's classpath asks a provider (`vm::MissingClasses`) for a top-level
  name its roots lack. `lower::TastyNir` finds the TASTy file that defines it in the `--cp` jars
  (`a.B$C$` → `a/B$C.tasty`, else `a/B.tasty`), lowers the whole file with `FromTasty` in a
  universe of its own over the library (Scala Native's view, ADR 0112) and the jars, and serves
  each of its NIR files once.
- **Refusals**: a member whose body is not read throws `InternalError` (the existing
  unsupported-feature refusal when reached); a file refused whole is a missing class, and the
  expansion that missed it is refused as "a macro implementation read from TASTy: <reason>
  (<class>)", also when the macro caught the error. A name without TASTy keeps the missing-class
  error. Macro calls inside such a file are refused (no nested expansion while the VM runs).
- **Cache**: `cache_dir()/tasty-nir/<key>/a/B$.nir`, then `a/B.lowered`; `a/B.refused` holds the
  reason (negative entry). The key hashes the jar's path, size and time, those of every jar of
  the universe, and our build, Scala and Scala Native versions; files are written to a staging
  name and renamed; entries unused for 30 days are pruned as compiled scripts are.
- **Lazy VM**: `scivolo-jvm` starts the macro VM on the first macro call, with or without
  `--macro-cp`, whose NIR comes first and is preferred; a compile without macro calls starts none.
- Scripts, the REPL and AOT type against the library image only: no JVM-only jar reaches their
  typer, so they install no provider.

## Alternatives
- Lowering the whole jar ahead: rejected, it pays for and refuses classes no macro uses.
- Lowering the static closure of the implementation before the call: rejected, it
  over-approximates and needs a scan of NIR dependencies.
- A tree interpreter as dotty's `Splicer`: rejected, a second evaluator beside the VM.
- Sources jars: rejected, not every library publishes them and they need the full typer.

## Consequences
- A macro sees Scala Native's library, as with `--macro-cp` (ADR 0112); Java and Scala 2
  callees have no TASTy and stay missing classes.
- The first use of a class pays its lowering (the `twice` macro of the test library: about
  0.1 s cold, a cache read warm).
- The key includes the classpath: a class's NIR depends on other jars (inlined bodies, erasure),
  so scripts with different classpaths do not share entries.
