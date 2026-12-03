# Conformance

How the VM is checked against Scala Native's own test suites, and where it stands; then the own
frontend, the JVM and the Scala.js backends. Upstream's bugs are in
[upstream-bugs.md](upstream-bugs.md).

## Running

```sh
just fetch-libs                # once: Scala Native jars into ref/libs
scripts/sn-tests.sh all        # compile unit-tests (shared + native, Scala 3.9, JDK 21) with the
                               # JUnit plugin into tmp/sn-tests/nir; needs ref/scala-native at v0.5.13
scripts/sn-report.sh           # run them in the VM by group, print the table below
scripts/sn-run.sh Name -Other  # run test classes whose name contains `Name`, except `Other`
just ci-suite                  # all of it from scratch, as CI runs it on main (macOS arm64,
                               # Linux x86-64); the table is the job artifact tmp/sn-report/report.md
```

`tests/junit/runner.scala` is the test runner. The VM gives it the JUnit bootstrapper modules
through the externs in `crates/vm/src/natives/junit.rs`, because Scala Native's reflective
lookup needs metadata that its linker generates. Tests run from the root of `ref/scala-native`,
where their resource files are.

## Results (macOS arm64 and Linux x86-64 in CI)

| Group | Passed | Failed | Skipped |
|---|---:|---:|---:|
| language (`scala.*`) | 241 | 0 | 1 |
| scala.scalanative | 818 | 12 | 19 |
| java.lang | 587 | 1 | 3 |
| java.io | 283 | 0 | 0 |
| java.net | 122 | 0 | 4 |
| java.math | 778 | 0 | 0 |
| java.nio | 2747 | 0 | 4 |
| java.util | 3295 | 2 | 12 |
| java.util.concurrent | 3310 | 0 | 6 |
| niobuffer | 546 | 0 | 0 |
| posixlib | 65 | 0 | 1 |
| runtime | 29 | 0 | 0 |
| java.lang.invoke | 10010 | 0 | 0 |
| other | 54 | 8 | 0 |
| **total** | **22885** | **23** | **50** |

Counts are test methods of Scala Native 0.5.13's unit tests for Scala 3.9 and JDK 21, from macOS.
`other` holds the test classes outside the named packages. Linux does not fail the test of
`UnwindBacktraceTest` below, and skips eight that need a user other than root, as the CI container
runs as root.

`scripts/sn_gate.py` fails the report on a failure that `tests/sn/expected-failures.tsv` does not
list for the platform, on a listed one that passes and on a group with fewer passed tests than
`tests/sn/passed.tsv` says.

The 10 tests of `native/src/test/scala-3.9+` (`SafeZoneTest`) need the `SafeZone` object of
nativelib's `scala-3.9+` sources, which the published nativelib jar, built with Scala 3.3, lacks:
`scripts/sn-tests.sh` compiles them against those sources, and with the published jar they fail
with `NoClassDefFoundError: scala.scalanative.memory.SafeZone$` (8 in `other`, 2 in
`scala.scalanative`). With `just lib-jar nativelib`'s jar (`just lib-jar-report nativelib`) they
pass.

With the scalalib jar `just lib-jar scalalib` builds in place of the published one
(`just lib-jar-report scalalib`), every test passes, fails and skips as above. That jar holds
our NIR of all of scalalib's files lowered as one unit, as Scala Native's build compiles them, and
the published NIR of the classes Scala Native takes from Scala 2.13. It lacks 91 NIR files of the
published jar (case 1): 49 anonymous classes, 25 lambdas, 14 `ManifestFactory$*Manifest$`
objects, `RedBlackTree$partitioner$1$`, `TreeSet$sub$1$` and `Parser$ParseException`. Scala
Native's build with Scala 3.9.0 (`just lib-oracle`, tmp/lib/sn/scalalib) emits none of them, and
in the published jar no class outside the 91 refers to one (`just nir-dump` of each of its NIR
files, searched for `@` and their names), so the linker never reaches them.

A feature the VM lacks throws `java.lang.InternalError("scivolo: unsupported: …")`, a missing class
`NoClassDefFoundError`, a missing C function `UnsatisfiedLinkError`, so one gap fails a test
instead of the run.

## Known gaps behind the failures

- **Service providers.** `ServiceLoader` lists every provider `META-INF/services` names, so
  `ServiceLoaderTest.loadService`'s and `ServiceLoaderProviderTestOnJDK9`'s providers that are
  not opted in are found too (ADR 0007).
- **Stack traces of threads.** `Thread.getStackTrace` of the current thread lists its frames as
  on the JDK; `ThreadTest.currentThreadGetStackTrace` expects Scala Native's empty array
  (ADR 0008).
- **Object layout.** `IntrinsicsTest.sizeOfClassTest` expects the lock word multithreaded Scala
  Native adds to object headers; the VM keeps monitors outside objects (ADR 0003).
  `MonitorStarvationTest`, `ClassMonitorRootTest` and `StringBackingArrayMonitorRootTest` read
  that lock word (`MemoryLayout.Object.LockWordOffset`) and fail too.
- **ARM64 pointer authentication probe.** `UnwindBacktraceTest.featureInstructionsDoNotRaiseSigill`
  calls the C function `scalanative_arm64_unwind_pauth_lr_probe` of Scala Native's bundled
  libunwind, which the VM does not link.
- **Missing commands on the macOS runner.** `ProcessTest.childPathIsNotUsedToFindExecutable` and
  `nonExistentCommand` get `EACCES` instead of `ENOENT` in some runs (#591).
- **Continuations and virtual threads.** The VM has no continuations: `LinktimeInfo`'s
  `isContinuationsSupported` and `isMultiShotContinuationsSupported` are false, so the
  continuation tests take their unsupported path and the virtual-thread tests are skipped.
- **Static initializers.** Before `main`, Scala Native runs every `<clinit>` (of `@static`
  values) in the order of its linker's `Reach.done` hash map, which depends on how many
  definitions the program reaches, before the runtime's `init`; the VM runs the `<clinit>`s of
  the files before the library sorted by class name, after `init`, which the heap snapshot
  holds (#188). Our executables run all of them before `init` as Scala Native does, the
  libraries' then the program's, each sorted by class name. A dependency jar's file that
  replaces a library file counts as having a `<clinit>` only if the library's has one. Files
  added to a REPL session run theirs on first use of the class.
- **Endless waits (#579, decided by the user).** When every thread waits without a deadline
  (`lock.wait()` with no other thread), the JVM and Scala Native wait until the process is
  stopped; the VM ends the run with `scivolo: deadlock: every thread waits forever`, exit 1. No
  `catch` or `finally` runs; registered shutdown hooks run after the message and do not keep
  the run waiting. Test: `an_endless_wait_ends_the_run_as_a_deadlock`
  (`crates/scivolo/tests/scripts.rs`).

## Own frontend: parser, symbols, typer

- **Parser** (`just syntax-report`): tokens match dotty on all 5,893 files, trees and
  desugaring on 5,891.
- **Symbols from TASTy:** 99.8% of the library's signatures match Scala Native's mangled names.
- **Typer** (`just typer-report`): each file typed by dotty's oracle and ours,
  compared node by node, against the JDK; a parser error counts as `syntax errors` and a refusal
  as `unsupported`; tests/programs also against Scala Native's javalib. A `neg` file passes when
  its type errors equal those dotty's typer reports, by offset and message; otherwise it has
  `extra errors` with one at an offset where dotty reports none, else `errors differ` with
  another message at an offset of dotty's, else `missing errors` (ours a part of dotty's).

| Outcome | tests/programs | tests/pos | tests/neg | tests/programs (Native) |
|---|---:|---:|---:|---:|
| passed | 322 | 2858 | 161 | 317 |
| differ | 21 | 53 | 0 | 26 |
| warnings differ | 0 | 9 | 0 | 0 |
| rejected | 0 | 0 | 0 | 0 |
| errors differ (neg) | 0 | 0 | 13 | 0 |
| missing errors (neg) | 0 | 0 | 7 | 0 |
| extra errors (neg) | 0 | 0 | 0 | 0 |
| accepted (neg) | 0 | 0 | 0 | 0 |
| syntax errors (neg) | 0 | 0 | 259 | 0 |
| unsupported | 0 | 118 | 862 | 0 |
| crashed | 0 | 0 | 0 | 0 |
| skipped | 35 | 338 | 492 | 0 |

- **All phases** (`just neg-oracle`): dotty's tests/neg through scivolo-jvm against their `// error`
  markers, by line and count as dotty's test runner. Rows: `tests/neg-oracle/neg.tsv`. `accepted` are
  programs dotty 3.9.0 rejects, each with its issue in `tests/neg-oracle/accepted.tsv`; another one
  fails the recipe.

| Outcome | tests/neg |
|---|---:|
| passed | 526 |
| missing errors | 110 |
| errors elsewhere | 3 |
| refused | 1136 |
| accepted | 60 |
| crashed | 0 |
| timeout | 1 |
| skipped | 36 |

Refusals and differences of the frontend and the lowering:

- **GADT patterns** (ADR 0119). Refused:
  - pattern alternatives that narrow differently (`different GADT bounds from pattern
    alternatives`); scala-cli with Scala 3.9.0 compiles this file:

    ```scala
    sealed trait G[T]
    case class GI() extends G[Int]
    case class GS() extends G[String]
    def f[T](x: G[T], y: T): Any = x match
      case GI() | GS() => y
    ```

  - an implicit conversion found only for the qualifier's GADT approximation (`implicit conversion
    of a GADT-approximated qualifier`); scala-cli with Scala 3.9.0 compiles this file:

    ```scala
    import scala.language.implicitConversions
    sealed trait G[T]
    class R { def ext: Int = 1 }
    class K
    object K:
      given Conversion[K, R] = _ => R()
    case class GK() extends G[K]
    def f[T](x: G[T], y: T): Int = x match
      case GK() => y.ext
    ```

  - a block typed before its expected type is known, as an argument of an overloaded method, whose
    expression is a singleton that needs a GADT cast (`GADT cast of a singleton as a block's
    expression`); scala-cli with Scala 3.9.0 compiles this file:

    ```scala
    enum EQ[A, B]:
      case Refl[A]() extends EQ[A, A]

    object O:
      def h[T](t: T, u: Int): T = t
      def h[T](t: T, u: String): T = t

    def f[T](x: EQ[T, Int], a: Int): T = x match
      case EQ.Refl() => O.h[T]({ println("x"); a }, 1)
    ```

  - the shapes ADR 0119 names: a GADT parameter inside a union or intersection bound made equal to
    a type, and an extractor pattern outside a case that would need GADT mode.

  Typed differently from dotty (`just typer-compare`):
  - a block with a singleton expression as an `if` branch: one cast of the block where dotty has
    two, to the same type:

    ```scala
    enum EQ[A, B]:
      case Refl[A]() extends EQ[A, A]

    def f[T](x: EQ[T, Int], a: Int): T = x match
      case EQ.Refl() =>
        if a > 0 then { println("y"); a } else { println("z"); a }
    ```

  - `tests/pos/gadt-TypeSafeLambda`: `c.first` without dotty's cast (upstream bug 22).
- **`typeChecks`.** Code the parser or typer reports an error for is `false`. A construct the typer
  refuses, with no error reported before it, refuses the program, where dotty may answer; a
  refusal the typer undid by trying another way does not count (`z.n(x = y)`).
  `typeCheckErrors` lists the errors of the parser or of the typer and its inline expansions as
  dotty does (count, columns, kinds, the last reported first), and is refused for errors after
  a construct the typer refuses, of desugaring, outside the code, or of a missing name whose "did
  you mean" hint is not known. Their messages are ours (a
  compile error may have another message). Code that is not a constant string is an error
  whose `but was:` shows the argument as `codeOf` does, and is left out for an argument
  `codeOf` refuses. Open, not accepted: dotty lists an error of an inline expansion in an
  argument of an overloaded method twice, we once; with `inline def inner(): Int =
  compiletime.error("inner")` and `inline def outer(): Int = 1 + inner()`,
  `typeCheckErrors("outer()")` is two `Error(inner,outer(),…)` in dotty, one in ours.
- **Ambiguous given order (case 1).** An `Ambiguous given instances` error names the first two
  candidates `searchImplicit` finds ambiguous; we try the givens of a class in declaration order.
  dotty tries them in the order of `memberNames`, an immutable `Set` of names: insertion order up
  to four, else a `HashSet` of names hashed by their offset in the name table, which depends on the
  names entered before (`SimpleName.hashCode` is its `start`). With four givens we name the pair
  dotty names; with five, `scala-cli compile --server=false -S 3.9.0` of the file below names
  `given_Co_Array` and `given_Co_T_Int`, also with each `???` replaced by `new Co[...] {}` of its
  given's type, and `just typer-dump` names `given_Co_List` and `given_Co_T_Int`.

  ```scala
  trait Co[+A]
  class Foo
  class Sub extends Foo
  object Test:
    given [T]: Co[List[T]] = ???
    given [T]: Co[Sub] = ???
    given [A]: Co[Nothing] = ???
    given [T]: Co[(T, Int)] = ???
    given [T]: Co[Array[T]] = ???
    val v = summon[Co[java.io.Serializable]]
  ```
- **Macro annotations.** Refused: arguments other than literals or in several lists; on a
  definition the typer did not type (in a quote or library inline body), arguments at all; a class
  with an outer instance or erased parameters; a result that drops the annotated definition, returns
  a type, adds a top-level definition or one of another owner, or defines a symbol twice or defined
  elsewhere.
- **`@static`.** Refused: lazy values; members of an object whose companion is a value class or in
  another unit; methods and initial values that use the object's `this` or define local methods or
  classes; values whose companion class has lazy values and constructor parameters, parents but `Object`, or
  synthetic objects (Scala Native); a reference to a `@static` member of the library.
- **Erased definitions.** An erased argument or value must be pure by the inliner's
  `isElideableExpr` with `isPureExpr`'s type applications, or be an erased value of `scala.caps` or
  an inline value: some arguments dotty accepts are refused.
- **Tail recursion.** dotty's phases run `Erasure`, `TailRec`, `LambdaLift`; ours `lambda_lift`,
  `erasure`, `tailrec`. Before `lambda_lift`, `tailrec::name_vars` makes local methods loops and
  names the variables of members, which closures and local classes capture by value, so a closure
  made in an iteration sees that iteration's parameter (`tests/programs/tailcaptures`).
- **REPL commands.** `:jar`, `:dep`, `:doc` and `:settings` print `-- unsupported: <command>`, and
  `:help` lists only the commands that run. A `:load` of a path that exists but cannot be read
  prints `Couldn't read file "<path>": <error>`, and more than 16 nested `:load`s print
  `Couldn't load file "<path>": more than 16 nested :load commands`. `:imports` shows an identifier
  naming an inherited member of an imported object under its defining class, and a selector's bound
  as written.

## M4: dotty `tests/run`

```sh
just dotty-build    # ref/scala3 at 3.9.0 (sparse), each test compiled to NIR under tmp/dotty
just dotty-report   # run them; report.md and results.tsv (one line per test) under tmp/dotty
just dotty-native   # link the tests failing in the VM as Scala Native binaries, for the report
```

A test passes when `Test.main` exits normally and its stdout matches the `.check` file, if any.
As in dotty, a directory's files are compiled in groups by the `_N` suffix of their names, in
ascending order, each group seeing the output of the ones before it. Skipped: tests for one
platform, with Java sources, compiled partly by another compiler (a `_c3.0.2` suffix), or using
APIs the Scala Native javalib lacks (member reflection, processes, serialization). A VM failure
counts as failing in Scala Native too when the native binary fails the same way with the same
stdout, or does not link for a missing definition. A run with a filter updates only its tests'
rows.

Results:

| Outcome | Tests |
|---|---:|
| passed | 1504 |
| wrong output | 0 |
| crashed | 0 |
| fails in Scala Native too | 31 |
| compile failed | 1 |
| skipped | 173 |
| **total** | **1709** |

- **Fails in Scala Native too:** reflection Scala Native lacks (`getConstructors`,
  `getEnclosingClass`, `getEnumConstants`) and a `main` returning a value (`t4536`). Tests that
  need `Thread.getStackTrace` or `Runtime.totalMemory` pass in the VM, as do `i24573` (a
  missing lambda bridge) and `redundantParents` (`getInterfaces`) (ADR 0008).
- **Compile failed:** `i19394`, in Scala Native's compiler plugin (upstream bug 5).

### Through the Rust frontend

```sh
just dotty-lower-report   # typer, lowering and VM; lower-report.md and lower-results.tsv under tmp/dotty
```

Each single-file test is lowered by `scivolo-lower` and run in the VM. Tests failing in the VM when
compiled by Scala Native (`dotty-report`) are counted apart; refusals are grouped by the reason
the typer or the lowering gives. The programs of `tests/programs`, but those
`not-lowered.txt` there leaves out, run as `scivolo FILE.scala` with `SCIVOLO_FRONTEND=strict`
(`crates/scivolo/tests/lowered.rs`).

Results:

| Outcome | Tests |
|---|---:|
| passed | 1506 |
| wrong output | 0 |
| crashed | 0 |
| timeout | 0 |
| lowering refused | 0 |
| typer refused | 0 |
| parser refused | 0 |
| macro refused | 0 |
| frontend crashed | 0 |
| fails in the VM | 32 |
| skipped | 173 |
| **total** | **1711** |

- `Runtime.totalMemory`,
  `maxMemory` and `freeMemory`, which Scala Native's javalib lacks and the overlay adds (ADR
  0008), are typed through `libs/jdk-stubs/JdkMemberDeclarations.scala`.
- **`tests/run-macros`** (`just dotty-lower-report "" run-macros`): 311 of 321
  pass; the typer refuses two for classes Scala Native's javalib lacks, a platform limit:
  `java.lang.SuppressWarnings` (`annot-java-tree`) and `java.text.SimpleDateFormat`
  (`f-interpolator-tests`); 8 are skipped.
- **`-source 3.0` to `3.6` and `-migration` versions:** below 3.4 match types reduce as dotty's
  legacy matching does (a case with captures matched by a subtype comparison); below 3.6
  implicits rank by dotty's intermediate scheme; the typer refuses an implicit defined after the
  search below 3.6, a pair of implicits the two schemes rank differently in 3.6 and
  3.7-migration (dotty warns), and an inferred match type bound in 3.6-migration. Legacy
  constructs are errors, warnings or accepted by dotty's `MigrationVersion` table. `3.0-migration`
  (Scala 2 typing rules) and `-rewrite` are refused.
- **`-source future`:** typed as 3.9 with the parser's new-syntax rules; the typer refuses
  alphanumeric infix calls, types and extractor patterns not declared `infix`, and checks no
  other `future` rule (`future-migration` warns about them as dotty does).
- **Capture checking:** typed as dotty's typer types it (`ImpureFunctionN`, `@retains` trees);
  the typer's types drop `@retains`, `@retainsCap` and `@retainsByName` (the annotations are not
  refining and erase away; class files as dotty's). TASTy keeps a capture set of static
  definitions in the field of a class parameter, as dotty a type `retains[C]` or below source 3.9
  `new retains[C]()`, and refuses one of other references there and in pickled types. An inferred
  type tree keeps the capture sets of the type it is inferred from, emptied as dotty's
  `CleanupRetains` does (a type `T^` whole, so refused if `T` names other than static
  definitions), where that type is a function value's expected parameter type or the type of
  its right-hand side as the definitions it refers to tell it: a reference or call, with inferred
  type arguments that arguments of parameters of those types give, a conditional or match whose
  branches agree, a closure without an expected type. An overriding member keeps its overridden
  member's capture sets as they are (`explicifyTpt`). An inferred type in a definition that
  refers to a type with capture sets is refused if its own are not told so (unless a primitive
  type), as is a dependent function type whose refinement has capture sets, which dotty's
  function type parent approximates. The capture checker,
  which runs after the typer and leaves the NIR unchanged, is not run (#168). dotty pickles quotes before the capture
  checker, so their TASTy is the typer's: ours as dotty's, with the inferred type arguments of
  inline methods annotated `@caps.internal.inferred` (`PostTyper.markInferred`). Since the
  dropped annotations would be in the quote's inferred types, a quote is refused in a file that
  writes a capture set, an annotation, a function or a by-name type, and a quote that refers to
  a member whose type has a `retains` annotation (e.g. `List(1).view`).

### Baselines of the backends

`just conformance [ORACLE]` runs `programs-jvm`, `programs-js`, `aot-src-all` and `jvm-check` and
fails on a row other than its baseline `tests/conformance/ORACLE.tsv` (name, outcome, detail, note),
also on a better one, which `just conformance-record ORACLE` records. A row that is not as dotty's
carries a reason or an issue. CI runs the first three in every merge request
(`conformance:linux`), `jvm-check` on main (`conformance-classes:linux`).

### On the JVM

```sh
just dotty-jvm-report   # scivolo-jvm, then java -Xverify:all; jvm-report.md and jvm-results.tsv under tmp/dotty
just dotty-jvm-report "" run-macros   # tests/run-macros: jvm-report-run-macros.md
just programs-jvm       # tests/programs: programs-report.md and programs-results.tsv under tmp/jvm
just jvm-run FILE       # one file on java -Xverify:all against its .check
just jvm-check FILE     # its class files against scala-cli's, through javap
just jvm-lib-compile scalalib   # Scala's library file by file against dotty's; tmp/lib-jvm/scalalib
just jvm-lib-jar scalalib       # its class files and TASTy as a library jar; tmp/lib-jvm/scalalib/libs
```

`scivolo-jvm` writes class version 61 (Java 17) with stack map frames; its output is semantically
equivalent to scalac 3.9.0's, not byte-identical, and scala-cli compiles against the jars it writes.

Each test is compiled by `scivolo-jvm` (#142) and its `Test.main` called through reflection from
a `URLClassLoader` over the test's class path, as dotty's test runner calls it, on
`java -Xverify:all`; its output is compared with dotty's `.check`
file (run-macros: the one recorded in `tests/dotty-checks` where that exists), compiled from the
directory that holds `tests/`. Earlier compilation groups are compiled by scala-cli for the JVM;
a macro runs in the VM from the NIR lowered from their TASTy (ADR 0130).
Skipped: tests for another platform or compiled partly by another compiler; Java sources are
compiled (#242). Failures are grouped by the refusal or the first exception line.

Results:

| Outcome | tests/run | tests/run-macros |
|---|---:|---:|
| passed | 1697 | 319 |
| wrong output | 0 | 0 |
| verify error | 0 | 0 |
| linkage error | 0 | 0 |
| crashed | 0 | 0 |
| timeout | 0 | 0 |
| frontend crashed | 0 | 0 |
| jvm refused | 0 | 0 |
| lowering refused | 0 | 0 |
| typer refused | 0 | 1 |
| skipped | 14 | 1 |
| **total** | **1711** | **321** |

- **Typer refused (run-macros):** `annot-java-tree` needs `java.lang.SuppressWarnings`, which
  Scala Native's javalib lacks.
- **Tests with Java sources:** all pass.
- **Difference from dotty (open, not accepted):** a macro runs in the VM over Scala Native's
  library, so a macro implementation that reads the platform (`System.getProperty`,
  `scala.util.Properties`, runtime class names) sees Scala Native's; what it reflects on
  (`Symbol`s, types) is the JVM build's TASTy, as for dotty.
- **Platform limit:** `annot-java-tree` reflects on `java.lang.SuppressWarnings`, which Scala
  Native's javalib lacks; refused as `unresolved reference read from TASTy`.
- **Nested expansion (ADR 0149):** a macro implementation of an earlier group, lowered from its
  TASTy for the VM (ADR 0130), may call a macro (`quoted-liftable-derivation-macro`, `-2`,
  `quoted-ToExpr-derivation-macro`: `derives` with an inline `derived`) or expand a macro
  annotation (`annot-gen2`); that macro runs while the VM is idle; all four pass.

`just programs-jvm` compiles each of `tests/programs` with `scivolo-jvm`, runs it on
`java -Xverify:all` with the program's directory as resource root, as Scala Native embeds it, and
compares its stdout and stderr, in one stream, with its `.jvm.check` where Scala Native's output
differs from dotty's on the JVM (`just programs-jvm-record NAME` records dotty's), else with its
`.check` (Scala Native's output).
Results (`tests/conformance/programs-jvm.tsv`):

| Outcome | Programs |
|---|---:|
| passed | 355 |
| type errors (Scala Native APIs) | 17 |
| typer refused | 3 |
| **total** | **375** |

- **Dotty's JVM output (`.jvm.check`):** `bottomarrays`, `universaljoins`, `exprforms` (array
  class names), `classtags` (`ClassTag` of a nested array), `staticinit` (object initialization
  order), `unitarrays` (`Array[Unit]` elements), `bridges` (`getInterfaces` without the inherited
  ones), `modulewait` (a thread that waits for a class initializer is `RUNNABLE`), `staleslots` (a
  `ClassValue` that refers to itself is kept), `enumerations` (`Enumeration` names a value by
  reflection on getters, and a `private val` has none: `<Invalid enum: no field for #20>`);
  `closuretypes` throws `SecurityException` (a package named `java.*`), `matchtypearrays`
  `ClassCastException` (`Array[Any](a, a).asInstanceOf[Array[A]]`), `protectedaccess`
  `NoSuchMethodError` (upstream bug 31).
- **Scala Native APIs:** 17 programs import `scala.scalanative`, which the JVM build has not; they
  get dotty's error (`value scalanative is not a member of scala`), as dotty does on the JVM. The
  typer refuses `Ni26stackalloc` and `ptrassign` (assignment through a Scala Native pointer,
  `assignment to a non-variable`) and `lastrefusals`
  (`ambiguous implicit conversions`).

`just jvm-check-report` compiles each program of `tests/programs` and `tests/jvm` with scala-cli
3.9.0 (`-sourceroot` the repository, as `scivolo-jvm` names sources in pickled quotes) and with
`scivolo-jvm`, and compares their class files as `just jvm-check` does (#221); report and rows
under tmp/jvm-check. Results (`tests/conformance/jvm-check.tsv`, with the differing class files):

| Outcome | Programs |
|---|---:|
| same | 562 |
| differ | 9 |
| scalac failed | 37 |
| ours failed | 1 |
| skipped | 6 |

- **Upstream bug (case 3):** `inlinemirrors`, the anonymous mirror lacking `fromProduct` (upstream
  bug 9); `namedarrayspread`, the lifted array spread that dotty casts to `Seq`
  (upstream bug 25); `contextxxl`, the bridge's `Function1` closure of more than 22
  context parameters cast to `FunctionXXL`, and its `$deserializeLambda$` (upstream bug 18);
  `extensiontupling` (36), `canequalgivens` (54).
- **Export forwarder order (case 1):** the forwarders of a wildcard `export` come in declaration
  order; dotty's `Namer.exportForwarders` iterates `membersBasedOnFlags`, an immutable `HashSet`
  of names hashed by their offset in the name table, so its order depends on the names entered
  before, also by earlier runs of the same compile server. For the file below,
  `scala-cli --power compile --server=false -S 3.9.0 -d out Ord.scala` and
  `javap -p 'out/Ord$.class'` list `qxf qxe qxa qxb qxc qxd`; with
  `object Pre { def qxf = 6; def qxc = 3; def qxe = 5; def qxa = 1; def qxd = 4; def qxb = 2 }`
  before `Box2`, `qxa qxc qxd qxe qxf qxb`; we write `qxa qxb qxc qxd qxe qxf`.

  ```scala
  class Box2:
    def qxa: Int = 1
    def qxb: Int = 2
    def qxc: Int = 3
    def qxd: Int = 4
    def qxe: Int = 5
    def qxf: Int = 6

  object Ord:
    private val impl = Box2()
    export impl.*
  ```
- **Ours failed:** `tests/jvm/refused`, a refusal test: a super accessor's capture set naming
  `Outer.this`, which dotty pickles as `{other}`.
- **Scalac failed:** Scala Native APIs, programs dotty crashes on or rejects (case 3), and tests that
  compile against fixtures or class files of their own.
- **Differences open, not accepted:** the order of synthetic members (#605, #645), members,
  signatures and code (#607, #641); trait methods of classes in a package `java.*`, which the JVM
  does not load (`closuretypes`).

Scala's library (#222, ADR 0110): each of the 649 `.scala` files of `scala-library-3.9.0`'s
sources jar is compiled alone by `scivolo-jvm --scalalib` and its class files compared through
javap text, code and attributes apart, with dotty 3.9.0's from one run over the whole sources jar
with the library build's options without `-opt`. The published jar is no oracle: its build adds
the optimizer (1883 of its 3134 classes dotty also writes differ in code from dotty's) and takes
139 classes and 2.13's specialized ones from Scala 2.13. Results:

| Outcome | Files | Classes |
|---|---:|---:|
| same | 646 | 3261 |
| attributes differ | 1 | 1 |
| code differs | 2 | 11 |
| refused | 0 | |

- **Code differs:** the pickled quotes of `scala.quoted.FromExpr` and `ToExpr` (strings of
  TASTy).
- **Attributes differ (case 1):** `TrieMap`'s `FailedNode.string(int)` bridge names its parameter
  `x$0` in `MethodParameters` and `LocalVariableTable`, dotty's `lev`: the bridged
  `BasicNode.string` is Java, read from the published jar's class file without parameter names,
  where dotty's oracle compiles the Java sources with the library. Dotty compiling `FailedNode`
  against the jar names it `x$0` too.

`just jvm-lib-jar scalalib` packs those class files and TASTy into a library jar laid out as the
published one (ADR 0123): the classes scala3's build takes from Scala 2.13 and javac's come from
the published jar, a refused file's from dotty's run; `just dotty-jvm-report "" run
tmp/lib-jvm/scalalib/libs` types and runs tests/run against it, `just dotty-jvm-report "" run
tmp/lib-jvm/scalalib/libs/scala-library-3.9.0.jar` types them against the published jar and runs
them on ours. The jar is not ours alone: each report's first line counts its entries by origin.

### The Scala 3 compiler built by scivolo-jvm

```sh
just compiler-jar              # the compiler's 587 Scala files in one run, against the published jars
just bootstrap [--stage2]      # library and compiler from source, no Scala jar (examples/bootstrap-scala-compiler)
just dotty-compiler-report     # tests/run with the published compiler and with tmp/compiler-jar's
```

With the compiler `just bootstrap` builds (copied to `tmp/compiler-jar`), dotty's `tests/run`
compile and run as with the published `scala3-compiler` 3.9.0: 1,618 passed, 93 skipped of
1,711, the same rows for both (tests compiled against the published library).

### On Scala.js

```sh
just fetch-scala-js-ld         # once: the Scala.js linker scala-js-ld 1.23.0 into tmp/tools
just js-check FILE             # its Scala.js IR against dotty -scalajs's, but for hash-set orders, printed
just js-run FILE MAIN [full]   # linked by scala-js-ld (IR checked), run under node against its .check
just programs-js [FILTER] [full]   # tests/programs: report and results under tmp/js
just sjs-suite-report [cached]     # Scala.js's test suite, against dotty's (cached: dotty's last rows)
```

`scivolo-js` (ADR 0129) compiles Scala and its JavaScript interop (JS types and classes,
exports, `js.dynamicImport`, ADR 0131's checks) as dotty 3.9.0 `-scalajs` does: Scala.js IR 1.22 per class, with the JVM backend's class files and TASTy beside
it. The oracle is dotty's IR: `crates/js/tests/programs.rs` requires the `.sjsir` files of each
`tests/js` program byte for byte, but for the order of the static forwarders (dotty takes it from
a hash set of member names; case 1), links each with the IR checker on and runs it under node.
A program prints what its `.check` says, except where Scala.js prints otherwise (a `Double`
`6.0` as `6`); those programs have their own `.check` in `tests/js`.

`scivolo-js --link fast|full` links with the `scala-js-ld` of the distribution (none on Linux
arm64) as scala-cli does, with Scala.js's libraries and the IR checker on;
`--module-kind` (`NoModule`, `CommonJSModule`, `ESModule`, scala-js-ld's `--moduleKind`) links a
module, which needs no `main` method, as a script with top-level exports does; an ES module goes
to `main.mjs` so that node loads it as one, and the module of each other `moduleID` of
`@JSExportTopLevel` and of each `js.dynamicImport` (in a module only, as the linker requires) goes
beside it. A link removes the files of the last link into its directory, listed in
`.scala-js-ld.files` there, and refuses to overwrite any other file.
`crates/js/tests/link.rs` runs `moderate` in both modes, has node `require` and `import`
`tests/js/jsmodule` (top-level exports, `@JSImport` of a file beside it) and has scala-cli `--js` compile and run
`tests/jvm/tastylib/user.scala` against the output directory of its library (in CI on macOS,
where scala-cli is fetched). A construct the
generator does not support is refused by name (`tests/js/refused`).

`just programs-js` (fast mode) passes 293 of the 355 test programs that do not import
`scala.scalanative`; 37 print otherwise, 6 crash and 15 do not link, each as dotty `-scalajs`'s
own build prints, links or crashes; 4 are refused by the Scala.js backend (`@static` fields, on
which dotty crashes) (`tests/conformance/programs-js.tsv`). `just dotty-js-report` (fast mode,
honouring `// scalajs:` markers) passes 1,452 of the 1,462 of dotty's `tests/run` it runs (249
skipped): 2 print otherwise, 4 crash, 3 are refused, 1 has earlier groups
scala-cli does not compile (`transparent`); in full mode 1,437 pass, 12 print otherwise, 2 crash.

`just sjs-suite-report` (not in CI) checks out Scala.js 1.23.0's `test-suite` and `junit-async`
at their tag's commit, compiles the sources Scala.js's build compiles for its JS test suite
(NoModule, ES2015, JDK 21; its `require-scala2` directories and its Scala 2 macros
`Typechecking*.scala` left out, as dotty's `sjsJUnitTests` does) with a BuildInfo of that
configuration as one unit with `--leave-out-refused`, links them (IR checker on) with a runner
that calls the module initializers of Scala.js's `TestSuiteLinkerOptions` through their objects
(scala-js-ld takes no arguments for an initializer, so the static forwarders they name are not
called) and runs each JUnit test class under node, after `NonNativeJSTypeTestNatives.js`. A class
that passes with another number of tests than with dotty is `other tests`. A class whose code does not link is left out of the
link, a class that crashes node or runs over 120 s is reported so and the rest run on. dotty
3.9.0 (scala-cli `--js`) gets the same steps, the files it rejects left out, so that
`tmp/js/sjs-suite/report.md` lists the classes that pass with dotty only (the gap), those
that pass with scivolo-js only and those passing with neither; `files.tsv` and `classes.tsv`
hold the rows of both. Two classes fail with both for the setup: `ReflectionTest` (scala-js-ld
takes no runtime class name mapper) and, on a case-insensitive file system (macOS),
`ClassDiffersOnlyInCaseTest`. Results: 367 of the 371 files compile and 565 of the 567 test
classes pass, as with dotty.

`just neg-scalajs-report` compiles dotty's `tests/neg-scalajs` with `scivolo-js` and compares its
errors with their `// error` markers and `.check` files: 81 of the 83 files match.

### com-lihaoyi libraries from source

`just lib-source NAME` compiles each file of a library on its own and compares its NIR with
scala-cli's build of the whole module and, for the files that differ, with scala-cli's build of
that file alone. 1,777 of the 1,786 NIR files are the same as scala-cli's; 3 differ only in var
order; upickle's own 35 have no scala-cli oracle, as Scala 3.9 reports cyclic references in
`Api.scala`. Differences from both:

- **Quote type sharing** (fastparse `MacroInlineImpls$`, `MacroRepImpls$`, upickle-implicits
  `macros$package$`; case 1): a quote string writes a type it wrote before as a `SHAREDtype`
  where dotty writes it again, or the reverse. dotty shares types by object identity: a class
  reference read from TASTy (by name), one from a JDK class file (by symbol through the package's
  `this`) and an implicit-scope companion through its class's prefix are different objects;
  ours tells references apart by symbol, name and `this` only. The quote reads back as the same
  trees.

Against the whole-module build alone, sourcecode `Macros$`, mainargs `Macros$` and pprint
`package` differ (case 1: types shared across files, static forwarders of members a package
object inherits); compiled alone, dotty gives ours, mainargs' up to quote positions. upickle's
own 35 files have no scala-cli oracle (Scala 3.9 reports cyclic references in `Api.scala`).

### Scala Native's library through the Rust frontend

`just lib-compile MODULE` lowers each file and compares its NIR with Scala Native's 3.9.0 build
(`just lib-oracle`); files that differ only in the order of var slots count as `var-order`. The
`lib:linux` job (`just ci-lib`, on every push to main and on demand) fails on a file worse than its baseline in
tests/lib (`just lib-baseline-ci` saves them), a unit test passing on the published jars only, or
a test program `just lib-link` does not link and run as expected.

| Module | Files lowered | NIR same | var-order | differ |
|---|---:|---:|---:|---:|
| javalib | 601 of 601 | 3,414 | 82 | |
| nativelib | 103 of 103 | 709 | 10 | |
| auxlib | 15 of 15 | 86 | | |
| clib | 21 of 21 | 115 | | |
| posixlib | 67 of 67 | 270 | | |
| windowslib | 34 | 130 | | |
| scalalib | 649 of 649 | 4,392 | 17 | |
| test-interface-sbt-defs | 11 of 11 | 26 | | |
| test-interface-common | 13 of 13 | 109 | | |
| test-interface | 8 of 8 | 45 | | |
| junit-runtime | 51 of 51 | 149 | | |

clib, posixlib, scalalib, javalib and nativelib pass Scala Native's unit tests on our jars as on
the published ones (`just lib-jar-report`). `lib-compile` lowers javalib's `WindowsPath.scala`
and `WindowsPathParser.scala` as one unit, as Scala Native's build does: alone, the join of
`PathType`'s case objects read from TASTy also has their `Mirror.Singleton` parent and erases to
it, as in dotty's separate compilation. Likewise nativelib's `UnsafePackageCompat.scala`,
`unsafe/package.scala` and `unsafe/Ptr.scala`: alone, `unsafe/package$` lacks the call of the
trait's empty `$init$` (upstream bug 10), and the inline accessor `inline$rawptr$i1` sits at the
template's end, as dotty places the accessor of a member read from TASTy. Together, it sits at
`Ptr.rawptr`'s offset taken in the trait's source, inside a doc comment, as dotty places the
accessor of a member of another file of the run (`AccessProxies.accessorDef`). An offset past
the end of that source sits at its end, where dotty's column runs on along the last line
(case 1: a debug position, not representable in a unit's offsets). `lib-jar nativelib` lowers all
of nativelib's source directories as one unit, as Scala Native's build does.

`just lib-tasty MODULE` lowers the module's files as one unit, as Scala Native's build compiles
them in one run, and compares each TASTy file with that build's by meaning (ADR 0153): trees,
names, positions, comments and attributes with each back reference resolved; where only one side
shares a tree is counted. All files of clib, posixlib and auxlib are the same, 182 of nativelib's
190 and 766 of javalib's 806; the others differ in positions (#627, #547), but for `Pattern`
(`PatternSyntaxException` of the JDK in that build, of javalib in ours) and `ClassValue` (#628).
Sharing differs (case 1, as in **Quote type sharing** above) as dotty writes a type again
where it is another object. A package's reference read from TASTy (the package's `termRef`), the
qualifier of an import or a path written in the source and the package's `this` are three objects,
all pickled `TERMREFpkg`; a reference through an import or a written path names its symbol, one
read from TASTy or through its owner's `this` its name (`designatorFor`); an implicit-scope
companion is reached through its class's prefix. Ours tells apart only the package's `this` from
its reference and a reference by name from one by symbol. Both read back as the same types. Other
sharing differences: an inline call's expansions share the parts of the inline body no parameter
changes (`SHAREDterm` to the first expansion; ours copies them). The checked-in `libs/javalib-tasty-0.5.13.jar` is ours (`just javalib-tasty`).

`just lib-compile scalalib` lowers each file of Scala Native's scalalib alone against Scala's
library, its `LazyVals` replaced by Scala Native's (`scripts/scalalib_sources.py`). As in Scala
Native's build of the whole module, a selection of a synthetic member of a case class of Scala's
library (`(a, b).hashCode()`) selects the member it overrides (`Any.hashCode`): those members do
not exist yet while a class of the same run is typed. It lowers `quoted/ToExpr.scala` and
`quoted/FromExpr.scala` as one unit with `Predef.scala`, `math/BigInt.scala`,
`collection/Iterable.scala` and `collection/Factory.scala`: their quotes' holes have types of those
files' signatures, whose `scala` prefix is the package's `this` when typed from source and the
package's reference when read from TASTy, which type sharing tells apart. Alone, dotty
(scala-cli) and ours pickle the same quotes, which differ from the whole-module build's.
`lib-jar scalalib` lowers all files as one unit, as Scala Native's build does. There,
`ProcessImpl`'s `$N$` names of pattern definitions (`CompoundProcess`'s `$1$`, `DummyProcess`'s `$3$` in dotty, `$3$` and `$2$`
in ours) follow the order in which the member classes of `ProcessImpl` are completed. Dotty
completes `CompoundProcess` first when a name lookup on `ProcessImpl`'s self type
(`ProcessImpl & Process.type`, `Process` of the same run) computes its members as seen from it
(`Typer.findRef`, `Types.findMember`, `ClassDenotation.addInherited`,
`SingleDenotation.computeAsSeenFrom` forcing the class's info); our lookup does not complete
member classes. `Process.scala`, `ProcessBuilderImpl.scala` and `ProcessImpl.scala` alone: dotty
`$3$`, ours `$2$` for `DummyProcess`; without `Process.scala` both `$2$`. Case 1: private names,
the same meaning. `DummyProcess`'s is a local of its constructor; `CompoundProcess`'s lazy value,
its initializer's closures (static methods of `ProcessImpl`) and its companion's `VarHandle` are
referenced only by the 5 other differing files, all of `ProcessImpl.scala`, which has no inline
methods whose TASTy could refer to them; `ProcessImpl` and `CompoundProcess` are
`private[process]`, so no source outside the package names them.

## Native executables

`just aot-src-all`: 363 of 375 test programs build from source with `scivolo-aot` and pass; the
others with their reasons are in `tests/conformance/aot-src-all.tsv`.

## M5: scala/scala `test/junit`

```sh
just m5-build    # ref/scala2 at v2.13.18 (sparse), compiled with Scala 3.9 into tmp/m5
just m5-report   # run each test class; report.md and results.txt under tmp/m5
```

Since Scala 3.8 the standard library is compiled by Scala 3, so scala/scala's JUnit tests for
it (v2.13.18, the version it is based on) are compiled with Scala 3.9 and Scala Native's JUnit
plugin, minus the files Scala Native's denylist for 2.13.18 excludes. Files that do not compile
with Scala 3 are dropped until the rest does; `AssertUtil` gets one Scala 3 fix. Each test
class runs in its own VM, 900 s at most.

Results: of 104 files, 92 compile; all 867 tests in their 112 classes pass.

- **Not compiling with Scala 3 (12 files):** ambiguous givens (`BuildFromTest`,
  `DecoratorsTest`), missing `ClassTag`s, `==` between unrelated types, and overloads that
  Scala 3 resolves differently (`SortingTest`, `ArraySortingTest`, `RicherTest`).
- **Slowest:** `ListSetTest.hasTailRecursiveDelete` builds a 50,000-element `ListSet`, a
  quadratic 1.25 billion `==` on boxed `Int`s.
