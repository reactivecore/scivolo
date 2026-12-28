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
  and class directories (`a.B$C$` → `a/B$C.tasty`, else `a/B.tasty`), lowers the whole file
  with `FromTasty` in a universe of its own over the library (Scala Native's view, ADR 0112) and
  the `--cp` entries, and serves each of its NIR files once.
- **Refusals**: a member whose body is not read throws `InternalError("scivolo: unsupported:
  <reason> (<member>)")`; the VM records it when thrown during an expansion, so the expansion is
  refused as "a macro implementation the VM cannot run: …" also when the macro caught it. A
  member of a class in a quote is code of the calling program: the method with the quote throws. A
  file refused whole is a missing class, and the expansion that missed it is refused as "a macro
  implementation read from TASTy: <reason> (<class>)", also when the macro caught the error. A
  macro call inside such a file (TASTy holds it unexpanded) runs while the VM is idle (ADR
  0149); one that fails becomes such a throw of "a macro call in a macro implementation read
  from TASTy", so only an expansion reaching it is refused.
- **Java interfaces** of the `--cp` entries without TASTy (`org.scalatest.compatible.Assertion`)
  are lowered from their class files as a Scala trait of their abstract methods, the NIR its
  Scala Native build has; a generic one, one with a default or static method, a field or a
  generic method, and a Java class, are refused whole, as a file refused. Other names without
  TASTy (a Scala 2 class) keep the missing-class error.
- **JDK classes javalib lacks** (`java.time.Duration`) are declared in that universe by the class
  files of the JDK the sources are typed against (ADR 0107), so a body naming one
  (`TypeRepr.of[Duration]`, `'{ Duration.ofSeconds(1) }`) is read; a class the library has keeps
  the library's members. They have no NIR: an expansion that runs one is refused as "running JDK
  class …, which Scala Native's javalib lacks", also when the macro caught the error. Without a
  JDK such names stay missing.
- **TASTy of older compilers** is read as dotty 3.9's `TreeUnpickler` reads it: the source path
  from the Positions section when there is no `SOURCEFILE` attribute (before 3.4), quote
  patterns encoded as `QuoteMatching` extractors (before 3.5) decoded into quote patterns
  (`QuotePatterns.decode`), type blocks read (`readTpt`), and a pattern's type variable defined
  before an inferred type outside its case refers to it.
- **Cache**: `cache_dir()/tasty-nir/<key>/a/B$.nir`, then `a/B.lowered`; `a/B.refused` holds the
  reason (negative entry). The key hashes the jar's path, size and time, those of every jar of
  the universe and of the JDK, the quirk members declared (ADR 0152), and our build, Scala and
  Scala Native versions; files are written to a staging name and renamed; entries unused for 30
  days are pruned as compiled scripts are. A class directory has no entry: its files are lowered
  once per process.
- **Classes of suspended files**: a run that suspends files for macros of the run pickles the
  classes of some of them into outlines beside the earlier runs' classes (#1140): a file
  suspended while inlining, with the TASTy pickled before, and a file suspended while typed
  whose suspended calls all expand to the declared type of the inline calls around them (no
  transparent call, no `typeChecks` code, no macro annotation), so that its declarations are
  those of its later run. The later runs' lowering universes read them, so an implementation
  compiled earlier that names such a class (`Expr[Big]`, `'{ Big($s) }`) is read; they have no
  NIR, so an expansion that runs the class's code misses it, a `NoClassDefFoundError` that
  suspends the calling file as dotty's `Interpreter.suspendOnMissing` does. Any other file has
  no outline, and its classes stay missing.
- **Suspended files in the first run's lowering** (#1500): dotty's phases derive what a class makes
  of the classes it extends or uses (trait setters, accessors of outer classes, super accessors,
  bridges) from the symbols of any unit of the run, suspended or not. Our phases enter it while
  they walk the class, so a run lowers, beside the files it keeps, the trees of the suspended
  files whose declarations are final (those with an outline), their macro calls as ordinary
  calls, and drops them before it generates code; their diagnostics come from their later run.
  A file that refers to any other suspended file is suspended with it.
  A later run numbers a file's `$N$` names (pattern values) as the run that suspended it, as the
  kept classes refer to them.
- **Classes compiled again** (#1389): sbt deletes the class files of the sources it compiles
  again, so a class path macro may name a class only the run's sources define. The provider
  records the top-level names each lowered file refers to and its universe lacks
  (`a/B.unresolved` in the cache). An expansion that such a gap refuses suspends the calling
  file; its outline declares the class to the next run, which lowers the files naming it again.
  A file with an outline for the first time counts as progress, also when the run compiled
  nothing. dotty reads the macro's class file, whose quotes name the class only in their pickle,
  and expands in the first run. A transparent call has no outline, so one in the only file
  defining the class stays refused.
- **Classes of earlier runs**: a later run's typer reads the classes an earlier run compiled from
  the TASTy it wrote, with projections `C#A` to an alias of class type `C` reduced to the alias,
  as dotty's suspended run sees the symbols typed from source (`reduceProjection`); class path
  TASTy keeps them, as dotty's `TreeUnpickler.makeSelect` does (#1062).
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
- Class directories keyed by their path and time: rejected, a directory's time does not change
  with its nested files, so a rebuilt directory would be served stale NIR.
- Class directories left to `--macro-cp`: rejected, a macro compiled for the JVM in a directory
  would be refused where dotty runs it.
- Nested macro calls refused with their file: rejected, it refuses every macro of a file with
  one inline macro call anywhere (ScalaTest's assertions); they run as ADR 0149 decides.
- The JDK classes' code ported to the overlay or run from class files: rejected, a JDK library
  port or a second VM, for macros that mostly only name the classes.
- Java interfaces as overlay traits of the libraries that need them: rejected, a patch per
  library; Java code (class bodies, default methods) stays out of reach either way.
- Classes of suspended files as placeholders the unpickler makes from the signatures it reads:
  rejected, member types beyond the erased signature, extractors and quotes need the real
  declarations.
- The earlier runs' typed symbols kept for the later runs: rejected, each run types in a new
  universe; their TASTy differs from the typed symbols only where dotty's unpickler skips a
  reduction the typer makes.
- Every file that refers to a suspended one suspended too: rejected, dotty accepts a file that
  defines a macro and extends a trait of the file that calls it.
- The files kept typed again against the outlines of the suspended ones: rejected, it types them
  twice, where lowering the suspended files costs less.
- NIR of the run's classes lowered in the run that typed them, as `scivolo-aot` has it: rejected,
  that universe has the JVM's view of the library, not Scala Native's (ADR 0112).

## Consequences
- A macro sees Scala Native's library, as with `--macro-cp` (ADR 0112); a macro reaching a Java
  class with code is refused, a Scala 2 callee stays a missing class.
- A macro defined in a `--cp` class directory pays its lowering on every compile.
- play-json 3.0.6 (TASTy of Scala 3.3.3) `Json.format` expands from its jars alone
  (`just from-tasty-libs`); ScalaTest 3.2.20's assertions too (`docs/tested.md`).
- The first use of a class pays its lowering (the `twice` macro of the test library: about
  0.1 s cold, a cache read warm).
- The key includes the classpath: a class's NIR depends on other jars (inlined bodies, erasure),
  so scripts with different classpaths do not share entries.
- A class path macro whose implementation calls another macro runs that macro's current version:
  dotty pickles TASTy before it inlines, so only the class file holds the expansion it was
  compiled with, and dotty runs that. With only the inner macro compiled again and a stale class
  directory, ours expands the new version (`(3,103,2)` where dotty prints `(3,102,2)`,
  `a_macro_on_the_class_path_runs_the_new_version_of_a_macro_it_calls`, #1213); a difference of
  case 1, as a build tool compiles both again.
