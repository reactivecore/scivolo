# Conformance

Results of the upstream test suites, accepted and open differences from dotty and Scala Native, and
known refusals, for each application. Bugs of dotty, Scala Native and Scala.js are in
[upstream-bugs.md](upstream-bugs.md).

| Part | Compared with |
|---|---|
| [Frontend](#frontend), shared by all applications | dotty's trees, errors and tests |
| [Interpreter](#interpreter) (`scivolo`) | Scala Native's unit tests, dotty's `tests/run`, scala/scala's JUnit tests |
| [Native-Compiler](#native-compiler) (`scivolo-aot`) | the test programs' expected output |
| [JVM-Compiler](#jvm-compiler) (`scivolo-jvm`) | dotty's tests, class files, library and compiler |
| [JS-Compiler](#js-compiler) (`scivolo-js`) | dotty's Scala.js IR, Scala.js's test suite |
| [Web Browser](#web-browser) (`scivolo-web`) | the REPL transcripts |
| [Libraries from source](#libraries-from-source) | Scala Native's and scala-cli's NIR and TASTy |

The reference versions are Scala 3.9.0, Scala Native 0.5.13, Scala.js 1.23.0 and JDK 21. The cases
are those of [CLAUDE.md](../CLAUDE.md) (Differences from dotty): 1 does not matter, 2 is better and
equivalent, 3 is an upstream bug. *Open* differences are not accepted.

`just conformance [ORACLE]` runs `programs-jvm`, `programs-js`, `aot-src-all`, `aot-src-release`,
`aot-sn-tests` and `jvm-check` and fails on a row other than in its baseline
`tests/conformance/ORACLE.tsv`, also on a better one. The `aot` ones fail after 20 minutes each,
their build included, with the end of their stderr: the step or test class that was running.
`just conformance-record ORACLE` records the rows. A row that is not as dotty's has a reason or an
issue. CI runs `jvm-check` on main and the others in every merge request.

## Frontend

### Frontend results

| Recipe | Compares | Result |
|---|---|---|
| `just syntax-report` | tokens of 5,893 files with dotty's | all match |
| `just syntax-report` | trees and desugaring of these files | 5,891 match |
| | library signatures read from TASTy with Scala Native's mangled names | 99.8% match |

`just typer-report` types each file with dotty and with ours against the JDK, and `tests/programs`
also against Scala Native's javalib. It compares the typed trees, for `neg` files the typer's
errors by offset and code, by message where one of them has no code. *missing errors* are a part
of dotty's, *extra errors* have one at an offset where dotty has none, *errors differ* another
error.

| Outcome | tests/programs | tests/pos | tests/neg | tests/programs (Native) |
|---|---:|---:|---:|---:|
| passed | 347 | 2871 | 339 | 340 |
| differ | 16 | 54 | 0 | 23 |
| warnings differ | 0 | 9 | 0 | 0 |
| rejected (#767–#769) | 0 | 19 | 0 | 0 |
| errors differ (neg) | 0 | 0 | 7 | 0 |
| missing errors (neg) | 0 | 0 | 99 | 0 |
| extra errors (neg) | 0 | 0 | 28 | 0 |
| crashed, accepted (neg) | 0 | 0 | 0 | 0 |
| syntax errors (neg) | 0 | 0 | 259 | 0 |
| unsupported (refused) | 0 | 86 | 570 | 0 |
| skipped | 36 | 337 | 492 | 0 |

`just neg-oracle` compiles dotty's `tests/neg` with `scivolo-jvm` and compares the errors with the
`// error` markers by line and count. Rows: [neg.tsv](../tests/neg-oracle/neg.tsv), a refused
test with the phase that refused it. A program dotty rejects that we accept gets its outcome from
its row in [accepted.tsv](../tests/neg-oracle/accepted.tsv), with its issue: *missing warning
error* (a warning `-Werror` turns into an error), *deferred* (a feature not yet supported, e.g.
capture checking), *dotty limit* (dotty stops on its recursion limit or a cyclic reference). An
*accepted* test, without a row there, fails the recipe, as does a row of a test that is not accepted
or an outcome, missing errors or first error elsewhere other than in neg.tsv. A new timeout runs
once more. The `conformance:linux` job runs it.

| Outcome | tests/neg |
|---|---:|
| passed | 1216 |
| missing errors | 143 |
| errors elsewhere | 18 |
| refused | 438 |
| accepted (missing warning error, deferred, dotty limit) | 17 |
| crashed | 0 |
| timeout | 0 |
| skipped | 40 |

### Frontend differences

- **Ambiguous givens (case 1).** An `Ambiguous given instances` error names the first two ambiguous
  candidates. We try the givens of a class in declaration order, dotty in that of a hash set of
  names, which depends on the names entered before. They can differ from five givens on: for the
  file below `scala-cli compile --server=false -S 3.9.0` names `given_Co_Array` and
  `given_Co_T_Int`, `just typer-dump` names `given_Co_List` and `given_Co_T_Int`.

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
- **GADT cast of a block.** A block with a singleton expression as an `if` branch has one cast,
  where dotty has two to the same type (`just typer-compare`):

  ```scala
  enum EQ[A, B]:
    case Refl[A]() extends EQ[A, A]

  def f[T](x: EQ[T, Int], a: Int): T = x match
    case EQ.Refl() =>
      if a > 0 then { println("y"); a } else { println("z"); a }
  ```
- **`tests/pos/gadt-TypeSafeLambda` (case 3):** `c.first` lacks dotty's cast (upstream bug 22).
- **`typeCheckErrors`.** The messages are ours. Open: dotty lists an error of an inline expansion in
  an argument of an overloaded method twice, we once. The program prints 2 with dotty, 1 with ours:

  ```scala
  import scala.compiletime.testing.typeCheckErrors
  inline def inner(): Int = compiletime.error("inner")
  inline def outer(): Int = 1 + inner()
  @main def test(): Unit = println(typeCheckErrors("outer()").size)
  ```
- **Code that is not a constant string** (`typeChecks`, `typeCheckErrors`): the error's `but was:`
  shows the argument as `codeOf` does, and leaves it out where `codeOf` refuses it.
- **Order of phases.** `lambda_lift` runs before `erasure` and `tailrec`, in dotty last. Local
  methods become loops and captured variables get their names before it, so a closure made in an
  iteration sees that iteration's parameters (`tests/programs/tailcaptures`).
- **Capture checking.** The capture checker does not run. Sources are typed as dotty's typer types
  them and drop `@retains`, `@retainsCap` and `@retainsByName`; class files are as dotty's.

### Frontend refusals

A refused program is an error that names the construct.

- **GADT patterns** (ADR 0119). Scala 3.9.0 compiles these files:
  - pattern alternatives that narrow differently (`different GADT bounds from pattern
    alternatives`):

    ```scala
    sealed trait G[T]
    case class GI() extends G[Int]
    case class GS() extends G[String]
    def f[T](x: G[T], y: T): Any = x match
      case GI() | GS() => y
    ```
  - an implicit conversion found only for the qualifier's GADT approximation (`implicit conversion
    of a GADT-approximated qualifier`):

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
  - a block as an argument of an overloaded method whose expression is a singleton that needs a
    GADT cast (`GADT cast of a singleton as a block's expression`):

    ```scala
    enum EQ[A, B]:
      case Refl[A]() extends EQ[A, A]

    object O:
      def h[T](t: T, u: Int): T = t
      def h[T](t: T, u: String): T = t

    def f[T](x: EQ[T, Int], a: Int): T = x match
      case EQ.Refl() => O.h[T]({ println("x"); a }, 1)
    ```
  - a GADT parameter inside a union or intersection bound that is made equal to a type;
  - an extractor pattern outside a case that would need GADT mode.
- **`typeChecks`, `typeCheckErrors`:** code in which the typer refuses a construct before it reports
  an error; a refusal the typer undid by trying another way does not count. `typeCheckErrors` also:
  errors after a refused construct, of desugaring, outside the code, or of a missing name whose
  "did you mean" hint is not known.
- **Macro annotations:** arguments other than literals or in several lists; any arguments on a
  definition in a quote or a library's inline body; a class with an outer instance or erased
  parameters; a result that drops the annotated definition, returns a type, adds a top-level
  definition or one of another owner, or defines a symbol twice or one defined elsewhere.
- **`@static`:** lazy values; members of an object whose companion is a value class or in another
  unit; methods and initial values that use the object's `this` or define local methods or classes;
  values whose companion class has lazy values and constructor parameters, parents but `Object`, or
  synthetic objects; a reference to a `@static` member of the library.
- **Erased definitions:** an argument or value that is neither pure (`isElideableExpr`, with the type
  applications of `isPureExpr`) nor an erased value of `scala.caps` nor an inline value. dotty
  accepts some of them.
- **Older source versions.** Match types reduce as dotty's legacy matching below 3.4, implicits rank
  by its intermediate scheme below 3.6, and legacy constructs follow its `MigrationVersion`.
  Refused:
  - an implicit defined after its search below 3.6;
  - a pair of implicits the two schemes rank differently in 3.6 and 3.7-migration (dotty warns);
  - an inferred match type bound in 3.6-migration;
  - `3.0-migration` and `-rewrite`.
- **`-source future`:** alphanumeric infix calls, types and extractor patterns not declared `infix`.
  `future-migration` warns about them as dotty does. Other `future` rules of the typer are not
  checked; the parser's are.
- **Capture sets in TASTy** (ADR 0126):
  - a capture set naming other than static definitions, in the field of a class parameter or in a
    pickled type; `T^` as an inferred type where `T` names such definitions;
  - an inferred type whose capture sets its expression does not tell, in a definition that refers to
    a type with capture sets, unless it is a primitive type;
  - a dependent function type whose refinement has capture sets;
  - a quote in a file that writes a capture set, an annotation, a function type or a by-name type,
    and a quote that refers to a member whose type has a `retains` annotation (`List(1).view`).

## Interpreter

### Scala Native's unit tests

```sh
just fetch-libs                # once: Scala Native jars into ref/libs
scripts/sn-tests.sh all        # compile the tests into tmp/sn-tests/nir; needs ref/scala-native
scripts/sn-report.sh           # run them by group
scripts/sn-run.sh Name -Other  # run test classes whose name contains `Name`, except `Other`
just ci-suite                  # all of it from scratch, as CI runs it on main
```

Test methods for Scala 3.9 and JDK 21 on macOS arm64; `other` holds the classes outside the named
packages. `scripts/sn_gate.py` compares a run with
[expected-failures.tsv](../tests/sn/expected-failures.tsv) and
[passed.tsv](../tests/sn/passed.tsv).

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

On Linux x86-64 the test of `UnwindBacktraceTest` does not fail, and eight tests that need a user
other than root are skipped, as the CI container runs as root.

The tests run from the root of `ref/scala-native`. `tests/junit/runner.scala` gets the JUnit
bootstrapper modules from the VM (`crates/vm/src/natives/junit.rs`).

### dotty's `tests/run`

```sh
just dotty-build           # compile each test with Scala Native to NIR under tmp/dotty
just dotty-report          # run them: report.md, results.tsv
just dotty-native          # link the failing tests with Scala Native, for the report
just dotty-lower-report    # through our frontend: lower-report.md, lower-results.tsv
just dotty-lower-report "" run-macros
```

A test passes when `Test.main` exits normally and stdout matches the `.check` file, if any. Files of
a directory are compiled in the groups of their `_N` suffixes. Skipped: tests for another platform,
with Java sources, compiled partly by another compiler, or using APIs Scala Native's javalib lacks
(member reflection, processes, serialization).

| Outcome | Compiled by Scala Native | By our frontend |
|---|---:|---:|
| passed | 1504 | 1506 |
| wrong output, crashed | 0 | 0 |
| timeout, refused, frontend crashed | | 0 |
| fails in Scala Native too | 31 | |
| compile failed | 1 | |
| fails in the VM when compiled by Scala Native | | 32 |
| skipped | 173 | 173 |
| **total** | **1709** | **1711** |

- **Fails in Scala Native too:** reflection Scala Native lacks (`getConstructors`,
  `getEnclosingClass`, `getEnumConstants`) and a `main` returning a value (`t4536`).
- **Compile failed (case 3):** `i19394`, in Scala Native's compiler plugin (upstream bug 5).
- **Pass here, fail in Scala Native (ADR 0008):** tests of `Thread.getStackTrace` and
  `Runtime.totalMemory`, `i24573` (a missing lambda bridge) and `redundantParents`
  (`getInterfaces`). The overlay adds `Runtime.totalMemory`, `maxMemory` and `freeMemory`.
- **`tests/run-macros`:** 311 of 321 pass, 8 are skipped, 2 are refused for classes Scala Native's
  javalib lacks: `java.lang.SuppressWarnings` (`annot-java-tree`) and `java.text.SimpleDateFormat`
  (`f-interpolator-tests`).

`crates/scivolo/tests/lowered.rs` runs the programs of `tests/programs`, but those of
`not-lowered.txt` there.

### scala/scala's `test/junit`

```sh
just m5-build    # compile the tests of v2.13.18 with Scala 3.9 into tmp/m5; needs `just m5-fetch`
just m5-report   # run each test class: report.md, results.txt
```

Files on Scala Native's denylist for 2.13.18 are left out; `AssertUtil` gets one Scala 3 fix. Each
class runs in its own VM for at most 900 s.

- 92 of 104 files compile; all 867 tests in their 112 classes pass.
- The other 12 do not compile with Scala 3: ambiguous givens (`BuildFromTest`, `DecoratorsTest`),
  missing `ClassTag`s, `==` between unrelated types, and overloads resolved differently
  (`SortingTest`, `ArraySortingTest`, `RicherTest`).

### Interpreter differences

A feature the VM lacks throws `java.lang.InternalError("scivolo: unsupported: …")`, a missing class
`NoClassDefFoundError`, a missing C function `UnsatisfiedLinkError`.

- **`SafeZone`.** The published nativelib jar, built with Scala 3.3, lacks the `SafeZone` object, so
  the 10 tests of `SafeZoneTest` fail with `NoClassDefFoundError`. They pass with our nativelib jar
  (`just lib-jar-report nativelib`).
- **Service providers** (ADR 0007). `ServiceLoader` lists every provider `META-INF/services` names,
  also those not opted in: `ServiceLoaderTest`, `ServiceLoaderProviderTestOnJDK9`.
- **Stack traces of threads** (ADR 0008). `Thread.getStackTrace` of the current thread lists its
  frames as on the JDK; `ThreadTest.currentThreadGetStackTrace` expects Scala Native's empty array.
- **Object layout** (ADR 0003). Monitors are outside objects, so object headers have no lock word:
  `IntrinsicsTest.sizeOfClassTest`, `MonitorStarvationTest`, `ClassMonitorRootTest`,
  `StringBackingArrayMonitorRootTest`.
- **ARM64 pointer authentication probe.** The VM does not link Scala Native's libunwind and its
  `scalanative_arm64_unwind_pauth_lr_probe`:
  `UnwindBacktraceTest.featureInstructionsDoNotRaiseSigill`.
- **Missing commands on the macOS runner.** `ProcessTest.childPathIsNotUsedToFindExecutable` and
  `nonExistentCommand` get `EACCES` instead of `ENOENT` in some runs (#591, open).
- **Continuations and virtual threads** are not supported: `LinktimeInfo`'s
  `isContinuationsSupported` and `isMultiShotContinuationsSupported` are false. The tests of
  virtual threads are skipped.
- **Static initializers.** Scala Native runs every `<clinit>` before the runtime's `init`, in the
  order of a hash map of its linker. The VM runs those of the files before the library by class name
  after `init`. Our executables run all of them before `init` as Scala Native does, the libraries'
  then the program's, each sorted by class name. A dependency's file that replaces a library file counts as having a `<clinit>` only
  if the library's has one. Files added to a REPL session run theirs on first use of the class.
- **Endless waits.** When every thread waits without a deadline, the JVM and Scala Native wait until
  the process is stopped. The VM ends the run with
  `scivolo: deadlock: every thread waits forever` and exit code 1. No `catch` or `finally` runs;
  shutdown hooks run after the message (`an_endless_wait_ends_the_run_as_a_deadlock` in
  `crates/scivolo/tests/scripts.rs`).

REPL commands:

- `:jar`, `:dep`, `:doc` and `:settings` print `-- unsupported: <command>`; `:help` lists only the
  commands that run.
- `:load` of a path that exists but cannot be read prints `Couldn't read file "<path>": <error>`;
  more than 16 nested `:load`s print
  `Couldn't load file "<path>": more than 16 nested :load commands`.
- `:imports` shows an inherited member of an imported object under its defining class, and a
  selector's bound as written.

## Native-Compiler

`just aot-src-all` builds each of `tests/programs` from source, runs it and compares its output with
the `.check` file. Rows: [aot-src-all.tsv](../tests/conformance/aot-src-all.tsv).

| Outcome | Programs |
|---|---:|
| passed | 399 |
| **total** | **402** |

The other 3 have an issue or a reason in the baseline:

- `structural` and `structuralopaques` stop when they call a method of a structural type
  (`dynmethod`, #175): the program stops when it reaches such a call;
- `resources`: resource files are not on the classpath of a source build.

`just aot-src-all release-full` does so with the optimizer of release builds (`aot-src-release`,
rows: [aot-src-release.tsv](../tests/conformance/aot-src-release.tsv)): 401 programs pass, `resources`
fails as above, and `traces` prints stack traces without the frames of inlined methods, as Scala
Native's release builds do.

### Scala Native's virtual thread tests

`just aot-sn-tests` compiles Scala Native's tests of virtual threads (`require-scala3-jdk21` of
`native` and `shared`, `require-scala3-jdk25`) and of continuations (`ContinuationsTest`,
`MultiShotContinuationsTest`) with Scala Native into NIR, links them with `scivolo-aot` into one
executable and runs each test class by itself, its tests in name order (`classes` of
`tests/junit/runner.scala`). Rows: [aot-sn-tests.tsv](../tests/conformance/aot-sn-tests.tsv).

| Outcome | Tests |
|---|---:|
| passed | 222 |
| crashed (class) | 1 |

- `MultiShotContinuationsTest` stops at its first multi-shot boundary (#1042),
  `cannotCaptureAcrossOneShotBoundary`; its five tests before it pass as they skip themselves
  without `isMultiShotContinuationsSupported`.

`just aot-munit SUITE SOURCES…` builds an MUnit suite from source and runs it through MUnit's
framework.

## JVM-Compiler

`scivolo-jvm` writes class version 61 (Java 17) with stack map frames. Class files have the meaning
of dotty's and are not byte-identical; scala-cli compiles against the jars it writes.

```sh
just dotty-jvm-report                 # dotty's tests/run
just dotty-jvm-report "" run-macros   # dotty's tests/run-macros
just programs-jvm                     # tests/programs
just jvm-check-report                 # class files of tests/programs and tests/jvm
just jvm-run FILE                     # one file on java -Xverify:all against its .check
just jvm-check FILE                   # its class files against scala-cli's, by scivolo-oracle
just jvm-lib-compile scalalib         # Scala's library file by file against dotty's
just jvm-lib-jar scalalib             # its class files and TASTy as a library jar
```

### JVM: dotty's tests

Each test's `Test.main` runs on `java -Xverify:all` and its output is compared with the `.check`
file (for run-macros that in `tests/dotty-checks`, if any). Earlier compilation groups are compiled
by scala-cli; macros run in the VM (ADR 0130). Skipped: tests for another platform or compiled
partly by another compiler.

| Outcome | tests/run | tests/run-macros |
|---|---:|---:|
| passed | 1697 | 319 |
| wrong output, verify error, linkage error, crashed, timeout | 0 | 0 |
| frontend crashed, backend refused, lowering refused | 0 | 0 |
| typer refused | 0 | 1 |
| skipped | 14 | 1 |
| **total** | **1711** | **321** |

- **Typer refused:** `annot-java-tree` reflects on `java.lang.SuppressWarnings`, which Scala Native's
  javalib lacks (`unresolved reference read from TASTy`); a platform limit.

### JVM: test programs

`just programs-jvm` runs each program on `java -Xverify:all`, with its directory as resource root,
and compares stdout and stderr with its `.jvm.check`, dotty's output on the JVM where Scala Native's
differs (`just programs-jvm-record NAME`), else with its `.check`. Rows:
[programs-jvm.tsv](../tests/conformance/programs-jvm.tsv).

| Outcome | Programs |
|---|---:|
| passed | 355 |
| type errors (Scala Native APIs) | 19 |
| typer refused | 1 |
| **total** | **375** |

The 20 that do not pass import `scala.scalanative`, which dotty rejects on the JVM too (E008). The
typer refuses one of them for another reason (`ambiguous implicit conversions`).

Programs with a `.jvm.check`:

| Program | On the JVM |
|---|---|
| `bottomarrays`, `universaljoins`, `exprforms` | array class names |
| `classtags` | `ClassTag` of a nested array |
| `staticinit` | object initialization order |
| `unitarrays` | `Array[Unit]` elements |
| `bridges` | `getInterfaces` without inherited interfaces |
| `modulewait` | a thread waiting for a class initializer is `RUNNABLE` |
| `staleslots` | a `ClassValue` that refers to itself is kept |
| `enumerations` | a value in a `private val` has no name: `<Invalid enum: no field for #20>` |
| `closuretypes` | `SecurityException`: a package named `java.*` |
| `matchtypearrays` | `ClassCastException`: `Array[Any](a, a).asInstanceOf[Array[A]]` |
| `protectedaccess` | `NoSuchMethodError` (upstream bug 31) |

### JVM: class files

`just jvm-check-report` compiles each program of `tests/programs` and `tests/jvm` with scala-cli
3.9.0 and with `scivolo-jvm` and compares the class files with `scivolo-oracle classes`: bytes
first, then the decoded class files up to the named rules of `crates/oracle/src/rules.rs`. Rows,
with the differing class files: [jvm-check.tsv](../tests/conformance/jvm-check.tsv).

| Outcome | Programs |
|---|---:|
| same | 562 |
| differ | 9 |
| scalac failed | 37 |
| ours failed | 1 |
| skipped | 6 |

- **Scalac failed:** Scala Native APIs; programs dotty crashes on or rejects (case 3); tests with
  several programs or that compile against a library of their own.
- **Ours failed:** `tests/jvm/refused`, a refusal test: a super accessor's capture set naming
  `Outer.this`, which dotty pickles as `{other}`.

### SemanticDB

`-Xsemanticdb` makes `scivolo-jvm`, `scivolo-js` and `scivolo-aot -d` write dotty's SemanticDB
files (ADR 0157), `scivolo-aot` beside the NIR. `just semanticdb-cmp [--platform js|native] PATH`
compiles each file alone with scala-cli 3.9.0 (for the JVM, Scala.js or Scala Native) and with
the Scivolo compiler and compares whole files; `crates/{jvm,js,aot}/tests/semanticdb.rs` check
those of `tests/semanticdb` in CI. dotty writes the same files on all three platforms.

| Compiler | Files | Same | Differ | Ours fails | dotty fails |
|---|---|---:|---:|---:|---:|
| `scivolo-jvm` | `tests/semanticdb` | 22 | 0 | 0 | 0 |
| `scivolo-jvm` | 40 of `tests/programs` (every ninth) | 29 | 9 | 0 | 2 |
| `scivolo-js` | `tests/semanticdb` | 21 | 0 | 1 | 0 |
| `scivolo-aot -d` | `tests/semanticdb` | 20 | 2 | 0 | 0 |

`scivolo-js` refuses `Definitions.scala` (#852). `scivolo-aot` names Java statics and the modules
of some imported library traits unlike dotty, from its library image (#853).

Of the nine, two differ only in the order of fake symbols (below); the others are open bugs
(#743, #755–#758) and a warning Scivolo lacks (#110). Warnings Scivolo does not report are absent
from the files' diagnostics: without `-Wunused` (#110), scalafix's `RemoveUnused` finds nothing in
sources Scivolo compiled.

### JVM: Scala's library

Each of the 649 `.scala` files of `scala-library-3.9.0` is compiled alone by
`scivolo-jvm --scalalib` and its class files are compared with those of one dotty run over all
sources without `-opt` (ADR 0110). The published jar is optimized and partly compiled by Scala 2.13,
so it is no oracle.

| Outcome | Files | Classes |
|---|---:|---:|
| same | 646 | 3261 |
| attributes differ | 1 | 1 |
| code differs | 2 | 11 |
| refused | 0 | |

`just jvm-lib-jar scalalib` lays the class files and TASTy out as the published jar (ADR 0123). The
classes scala3's build takes from Scala 2.13 and javac's come from the published jar, a refused
file's from dotty's run; each report's first line counts the entries by origin.

```sh
just dotty-jvm-report "" run tmp/lib-jvm/scalalib/libs                            # type and run against it
just dotty-jvm-report "" run tmp/lib-jvm/scalalib/libs/scala-library-3.9.0.jar    # only run against it
```

### JVM: the Scala 3 compiler

```sh
just compiler-jar              # the compiler's 587 Scala files in one run, against the published jars
just bootstrap [--stage2]      # library and compiler from source, no Scala jar
just dotty-compiler-report     # tests/run with the published compiler and with tmp/compiler-jar's
just bootstrap-report          # the same with the jars of `just bootstrap`, on the library it built
```

| Compiler | Test programs compiled against | Passed | Wrong output | Skipped | Total |
|---|---|---:|---:|---:|---:|
| published | published library | 1618 | 0 | 93 | 1711 |
| of `just bootstrap` (copied to `tmp/compiler-jar`) | published library | 1618 | 0 | 93 | 1711 |

Against the library `just bootstrap` builds, `i11114` differs: that library lacks Scala 2.13's
specialized classes. Results and differences of the bootstrap:
[examples/bootstrap-scala-compiler](../examples/bootstrap-scala-compiler/README.md#tests).

### JVM differences

- **Export forwarder order (case 1).** The forwarders of a wildcard `export` come in declaration
  order, dotty's in that of a hash set of names, which depends on the names entered before. For the
  file below, `scala-cli --power compile --server=false -S 3.9.0 -d out Ord.scala` and
  `javap -p 'out/Ord$.class'` list `qxf qxe qxa qxb qxc qxd`; with
  `object Pre { def qxf = 6; def qxc = 3; def qxe = 5; def qxa = 1; def qxd = 4; def qxb = 2 }`
  before `Box2`, `qxa qxc qxd qxe qxf qxb`. We write `qxa qxb qxc qxd qxe qxf`.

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
- **SemanticDB fake symbols (case 1).** The `SymbolInformation`s of symbols that only signatures
  name (the `_` of `F[_]`, members of refinements) come last, in the order we meet them; dotty's
  come in that of a hash set keyed by symbol ids and identity hash codes. For the file below,
  `just semanticdb-cmp` lists dotty's as `Box#[F][_]`, `hkArr().[F][_]`, `nested().[G][_]`,
  `size().[F][_]`, `nested().[F][_]`; ours as `size().[F][_]`, `Box#[F][_]`, `hkArr().[F][_]`,
  `nested().[F][_]`, `nested().[G][_]`. The set is the same.

  ```scala
  trait Sized:
    def size[F[_]](x: Array[F[Int]]): Int

  class Box[F[_]]

  object HkArrays:
    def hkArr[F[_]](x: Array[F[Int]]) = x
    def nested[F[_], G[_]](x: Array[F[G[Int]]]) = x
  ```
- **`TrieMap` (case 1).** The bridge `FailedNode.string(int)` names its parameter `x$0` in
  `MethodParameters` and `LocalVariableTable`, dotty's run `lev`: ours reads the bridged Java method
  from the published class file, as dotty does when it compiles `FailedNode` against the jar.
- **Upstream bugs (case 3):** `inlinemirrors` (9), `contextxxl` (18), `typechecksnotgiven` (21),
  `namedarrayspread` (25), `extensiontupling` (36), `canequalgivens` (54).
- **Open:** order of synthetic members (#605, #645); members, signatures and code (#607, #641).
- **Open:** trait methods of classes in a package `java.*`, which the JVM does not load
  (`closuretypes`).
- **Library quotes (case 1).** `jvm-lib-compile scalalib` lists 11 classes of `quoted/ToExpr.scala`
  and `FromExpr.scala` as differing: only the sharing in their pickled quotes (`SHAREDtype` or a type
  written again), which depends on what else is compiled in the run. dotty compiling each of the two
  files alone against the library's jar writes the same 99 class files as we do.
- **Open:** a macro runs in the VM on Scala Native's library, so an implementation that reads the
  platform (`System.getProperty`, `scala.util.Properties`, runtime class names) sees Scala Native's.
  The symbols and types it reflects on are the JVM's.

## JS-Compiler

`scivolo-js` (ADR 0129) writes the Scala.js IR (1.22) of dotty `-scalajs`, with class files and
TASTy.

```sh
just fetch-scala-js-ld             # once: the linker scala-js-ld into tmp/tools
just js-check FILE                 # its IR against dotty's, printed
just js-run FILE MAIN [full]       # linked, IR checked, run under node against its .check
just programs-js [FILTER] [full]   # tests/programs
just dotty-js-report [FILTER] [full]   # dotty's tests/run, with its `// scalajs:` markers
just sjs-suite-report [cached]     # Scala.js's test suite (cached: with dotty's last rows)
just neg-scalajs-report            # dotty's tests/neg-scalajs
```

Rows of `programs-js` (fast mode): [programs-js.tsv](../tests/conformance/programs-js.tsv).

| Suite | Passed | Wrong output | Crashed | Not linked | Refused | Of |
|---|---:|---:|---:|---:|---:|---:|
| `programs-js` (without `scala.scalanative`) | 293 | 37 | 6 | 15 | 4 | 355 |
| `dotty-js-report`, fast (249 skipped) | 1452 | 2 | 4 | | 3 | 1462 |
| `dotty-js-report`, full | 1437 | 12 | 2 | | | |

| Suite | Result |
|---|---|
| `sjs-suite-report`, files compiled | 367 of 371 |
| `sjs-suite-report`, test classes passed | 565 of 567, as with dotty |
| `neg-scalajs-report`, files whose errors match | 81 of 83 |

- **`programs-js`:** those that print otherwise, crash or do not link do so as dotty's. The backend
  refuses 4 for `@static` fields, on which dotty crashes.
- **`dotty-js-report`:** one more test has earlier groups scala-cli does not compile
  (`transparent`).
- **`sjs-suite-report`:** Scala.js 1.23.0's `test-suite` and `junit-async` for JS (NoModule, ES2015,
  JDK 21), without `require-scala2` and `Typechecking*.scala`, compiled as one unit and run by test
  class under node, also with dotty. The classes that fail fail with both: `ReflectionTest`
  (scala-js-ld takes no runtime class name mapper) and, on a case-insensitive file system,
  `ClassDiffersOnlyInCaseTest`. Report: `tmp/js/sjs-suite/report.md`. Not in CI.
- **Tests in CI:** `crates/js/tests/programs.rs` requires the IR files of each `tests/js` program
  byte for byte and runs them under node; `crates/js/tests/link.rs` tests the linker modes and
  modules, and scala-cli `--js` against our output.

### JavaScript differences

- **Static forwarders (case 1).** Their order in the IR is dotty's order of a hash set of names.
- **Output.** A program prints as Scala.js does (a `Double` `6.0` as `6`).
- **Refused:** the constructs in [tests/js/refused](../tests/js/refused).
- **Linker:** the distribution for Linux arm64 has no `scala-js-ld`. `--link` refuses to overwrite a
  file that is not of its last link (`.scala-js-ld.files`).

## Web Browser

`just web-test` runs the REPL transcripts of `tests/repl` in the browser's module under node, then
checks the time limit, refusals, completion, highlighting and single-file runs. The frontend and the
interpreter are those of `scivolo`.

- Transcripts that load files are left out.
- Threads, files, sockets, processes, `:load` and C libraries are refused (ADR 0127).

## Libraries from source

### Scala Native's library

`just lib-compile MODULE` lowers each file and compares its NIR with Scala Native's build on Scala
3.9.0 (`just lib-oracle`). Rows by file: `tests/lib/MODULE.tsv`. CI (`just ci-lib`) fails on a
worse file, on a unit test that passes on the published jars only, and on a test program
`just lib-link` does not link and run.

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

Scala Native's unit tests pass, fail and skip with our jars of clib, posixlib, scalalib, javalib and
nativelib as with the published ones, but for `SafeZone` (`just lib-jar-report`).

Some files are lowered as one unit, as separate compilation changes their NIR in dotty too:

- javalib: `WindowsPath.scala` and `WindowsPathParser.scala`;
- nativelib: `UnsafePackageCompat.scala`, `unsafe/package.scala` and `unsafe/Ptr.scala` (upstream
  bug 10);
- scalalib: `quoted/ToExpr.scala` and `quoted/FromExpr.scala` with `Predef.scala`,
  `math/BigInt.scala`, `collection/Iterable.scala` and `collection/Factory.scala`.

`just lib-jar` lowers all files of scalalib or nativelib as one unit. `lib-compile scalalib`
replaces `LazyVals` by Scala Native's (`scripts/scalalib_sources.py`).

`just lib-tasty MODULE` lowers a module as one unit and compares its TASTy files by meaning (ADR
0153):

| Module | Same | Of |
|---|---:|---:|
| clib, posixlib, auxlib | all | all |
| nativelib | 182 | 190 |
| javalib | 766 | 806 |

`libs/javalib-tasty-0.5.13.jar` is ours (`just javalib-tasty`).

Differences:

- **`var-order` (case 1):** the order of var slots, which Scala Native takes from a hash set.
- **Accessor position (case 1).** An inline accessor of a member of another file of the run sits at
  that member's offset. Past the end of its own source, ours sits at the end, where dotty's column
  runs on along the last line; a debug position.
- **`ProcessImpl` (case 1).** In the scalalib jar, names of pattern definitions in `ProcessImpl`
  differ (`CompoundProcess`'s `$1$` and `DummyProcess`'s `$3$` in dotty, `$3$` and `$2$` in ours):
  they follow the order in which its member classes are completed. The names are private and
  referenced only by `ProcessImpl.scala`'s own files.
- **Fewer NIR files (case 1).** The scalalib jar has our NIR and the published NIR of the classes
  Scala Native takes from Scala 2.13. It lacks 91 files of the published jar: 49 anonymous classes,
  25 lambdas, 14 `ManifestFactory$*Manifest$` objects, `RedBlackTree$partitioner$1$`,
  `TreeSet$sub$1$` and `Parser$ParseException`. Scala Native's build with Scala 3.9.0 emits none of
  them, and no other class of the published jar refers to them.
- **TASTy type sharing (case 1).** dotty shares types by object identity: references to one class or
  package read from TASTy, from a class file, through an import, through the package's `this` or
  through an implicit scope are different objects. Ours tells references apart by symbol, name and
  `this` only, so a type is written as a `SHAREDtype` where dotty writes it again, or the reverse.
  The trees read back are the same.
- **TASTy term sharing (case 1).** dotty shares the parts of an inline body no parameter changes
  between its expansions (`SHAREDterm`); ours copies them.
- **Open:** in javalib, `Pattern` (`PatternSyntaxException` of the JDK in that build, of javalib
  in ours) and `ClassValue` (#628).

### com-lihaoyi libraries

`just lib-source NAME` compiles each file of a library alone and compares its NIR with scala-cli's
build of the module, or of that file alone where they differ.

| NIR files | Count |
|---|---:|
| same as scala-cli's | 1,777 |
| differ only in var order | 3 |
| **total** | **1,786** |

- **TASTy type sharing in quotes (case 1),** as above: fastparse `MacroInlineImpls$` and
  `MacroRepImpls$`, upickle-implicits `macros$package$`.
- **Against the whole-module build only (case 1):** sourcecode `Macros$`, mainargs `Macros$` and
  pprint `package` (types shared across files, static forwarders of members a package object
  inherits). Compiled alone, dotty's NIR is ours, mainargs' up to quote positions.
- **No oracle:** upickle's own 35 files, as Scala 3.9 reports cyclic references in `Api.scala`.
