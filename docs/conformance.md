# Conformance

How the VM is checked against Scala Native's own test suites, and where it stands; then the own
frontend, the JVM and the Scala.js backends.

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
  holds (#188). A dependency jar's file that replaces a library file counts as having a
  `<clinit>` only if the library's has one. Files added to a REPL session run theirs on first
  use of the class.

## Upstream bugs to report

Found through the VM, not yet reported. Locations are in Scala Native v0.5.13 (`ref/scala-native`).
The VM fixes javalib bugs in its library overlay (`overlay/src`, ADR 0009).

Each **Reproduce** runs in an empty directory holding the files shown. Results are from Scala
3.9.0, Scala Native 0.5.13, scala-cli 1.14.0 and OpenJDK 21 on macOS arm64. Our results come from
the release binaries, run from the repository root:

- JVM: `target/release/scivolo-jvm -d out bug.scala`, then
  `java -Xverify:all -cp out:ref/libs/scala-library-3.9.0.jar bug`.
- VM: `target/release/scivolo bug.scala`.

1. **`LinkedTransferQueue.remove` reads `null.next`** (javalib): fixed in Scala Native 0.5.13,
   whose `q.remove("b")` on a queue without `b` returns `false`.
2. **`ForkJoinPool.helpAsyncBlocker` fails on other threads** (javalib): fixed in Scala Native
   0.5.13, whose `SubmissionPublisher.offer` from the main thread returns `-1` on timeout.
3. **`HashSet.containsAll`'s lambda throws** (javalib): fixed in Scala Native 0.5.13, whose
   `containsAll(Arrays.asList("a"))` returns `true`.
4. **A SAM lambda lacks its bridge** (nscplugin's lambda classes; dotty
   `tests/run/i24573.scala`).
   - For `trait ToInt[-T] extends (T => Int) { def apply(t: T): Int }`, the lambda class of
     `(s: String) => s.length` defines `apply(Object): Int` only; a call through `Function1`
     needs `apply(Object): Object`, which the JVM's lambda factory adds as a bridge.
   - Scala Native 0.5.13 fails to link it; minimal reproduction: `tests/programs/bridges`. With
     a generic result (`trait ConSR[+R] extends (String => R)`) 0.5.13 fails to link the lambda
     also when no call goes through `Function1`: `tests/jvm/sambridgesgeneric`.
   - Fix: emit the bridges of the functional interface's erased signatures. VM: synthesizes the
     bridge on dispatch (ADR 0008).
   - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 --native --native-version 0.5.13 bug.scala`

     ```scala
     trait ToInt[-T] extends (T => Int):
       def apply(t: T): Int

     def viaFunction[A, B](f: A => B, a: A): B = f(a)

     @main def bug(): Unit =
       val length: ToInt[String] = (s: String) => s.length
       println(viaFunction(length, "four"))
     ```

   - **Expected**: `4`, as on the JVM.
   - **Observed**: Scala Native fails at link time: `Found 1 unreachable symbols! Unknown method
     scala.Function1.apply(java.lang.Object): java.lang.Object, referenced from: method
     scala.Function1.apply$mcJJ$sp(long): long at Function1.scala:71`. The VM prints `4`.
5. **No static forwarder beside a `@static` method of the same name** (nscplugin,
   `scala-3/scala/scalanative/nscplugin/NirGenStat.scala:835`).
   - An object with `@static def foo` and an instance method `foo` of the same signature (e.g.
     through `@targetName("foo")`) fails to compile: "found existing public static method …
     cannot generate a static forwarder".
   - Scala 3's JVM backend skips forwarders whose name the companion class already has (dotty
     `tests/run/i19394.scala`).
   - Fix: skip the forwarder instead of reporting an error. VM and JVM: skip it, as dotty does
     (`tests/jvm/staticforwarders`).
   - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 --native --native-version 0.5.13 bug.scala`

     ```scala
     import scala.annotation.{static, targetName}

     class Foo
     object Foo:
       @static def foo: String = "foo"
       @targetName("foo") def fooBincompat: String = foo

     @main def bug(): Unit = println(Foo.foo)
     ```

   - **Expected**: `foo`, as on the JVM.
   - **Observed**: Scala Native reports at `class Foo`: `Unexpected situation: found existing public
     static method method fooBincompat in the companion class of Foo$; cannot generate a static
     forwarder the method of the same name in the object.` The VM and `scivolo-jvm` print `foo`.
6. **Static forwarders of inherited methods carry positions in the wrong file** (nscplugin,
   `scala-3/scala/scalanative/nscplugin/NirGenStat.scala:826`).
   - The forwarder's position is the member's span read against the current unit's source
     (`NirPositions.fromSpan`), even when the member is defined in another file.
   - auxlib's `scala.scalanative.runtime.BoxedUnit` forwarders to `equals`/`hashCode`/`toString`
     of `scala/runtime/BoxedUnit.scala` point into `scala/scalanative/runtime/BoxedUnit.scala`,
     past its end.
   - Fix: convert `sym.sourcePos`. Lowering: the same position as Scala Native.
   - **Reproduce**: with `A.scala` and `O.scala` below,
     `scala-cli compile --server=false --scala 3.9.0 --native --native-version 0.5.13 -d out A.scala O.scala`,
     then `target/release/scivolo-nir-dump --debug out/O.nir`.

     ```scala
     // A comment that makes the offset of the member below larger than the size of O.scala.
     class A:
       def inherited: Int = 1
     ```

     ```scala
     class O
     object O extends A
     ```

   - **Expected**: the forwarder `O::static inherited` has a position inside a source file, that of
     `inherited` in `A.scala`.
   - **Observed**: `@ O.scala:2:76`, zero-based, while `O.scala` has two lines. In the published
     `auxlib_native0.5_3-0.5.13.jar`, the forwarders of `scala/scalanative/runtime/BoxedUnit.nir`
     are at `BoxedUnit.scala:4:71` (`hashCode`), `3:42` (`equals`) and `4:106` (`toString`); that
     file has four lines. `target/release/scivolo-lower A.scala O.scala low` also gives
     `@ O.scala:2:76`.
7. **`-language:experimental.X` is named twice in `@experimental`** (dotty,
   `compiler/src/dotty/tools/dotc/typer/Checking.scala:964`).
   - `checkAndAdaptExperimentalImports` writes `-language:experimental.$sel` where `sel` already
     is `experimental.X`: `@experimental("Added by -language:experimental.experimental.erasedDefinitions")`.
   - Fix: `-language:$sel`. Frontend: the same text as dotty.
   - **Reproduce**: `scala-cli compile --server=false --scala 3.9.0 -d out bug.scala`, then
     `strings out/C.tasty | grep 'Added by'`.

     ```scala
     //> using options -language:experimental.erasedDefinitions

     class C
     ```

   - **Expected**: `Added by -language:experimental.erasedDefinitions`, the option as written.
   - **Observed**: `Added by -language:experimental.experimental.erasedDefinitions`, from dotty
     and from `scivolo-jvm`.
8. **Stale `.check` files in `tests/run-macros`** (dotty 3.9.0, `tasty-extractors-1`,
   `tasty-extractors-2`, `tasty-extractors-types`, `type-print`).
   - The checks print package prefixes as `ThisType(TypeRef(NoPrefix(), "immutable"))`; 3.9.0
     on Scala Native and on the JVM prints the pickled `TermRef` paths. `tasty-extractors-2` also
     expects `n.toString` in `productElement`, `type-print` other highlight colours.
   - Fix: re-record the checks. VM: compared with `tests/dotty-checks/run-macros`, recorded from
     dotty 3.9.0 on Scala Native.
   - **Reproduce**: the named tests of `ref/scala3/tests/run-macros`, on the JVM, the macro file
     compiled first as dotty's test framework does. In `tasty-extractors-1` (the others alike;
     `type-print` has `Macro_1.scala` and `Test_2.scala`):

     ```sh
     scala-cli compile --server=false --scala 3.9.0 --with-compiler -d m quoted_1.scala
     scala-cli compile --server=false --scala 3.9.0 --with-compiler --classpath m -d t quoted_2.scala
     scala-cli run --server=false --scala 3.9.0 --with-compiler --classpath m:t --main-class Test > out
     diff out ../tasty-extractors-1.check
     ```

   - **Expected**: no difference.
   - **Observed**: all four exit with 0 and differ from their checks, in 3 lines
     (`tasty-extractors-1`), 2 (`tasty-extractors-2`), 3 (`tasty-extractors-types`) and 4
     (`type-print`). `tasty-extractors-1` prints
     `TypeRef(TermRef(ThisType(TypeRef(NoPrefix(), "<root>")), "scala"), "Unit")` where the check has
     `TypeRef(ThisType(TypeRef(NoPrefix(), "scala")), "Unit")`. `tasty-extractors-2` prints
     `List(Ident("n"))` where the check has `List(Apply(Select(Ident("n"), "toString"), Nil))`.
     `type-print` colours `scala.collection.immutable.List` differently. Not run on Scala Native.
9. **Anonymous mirrors in inline bodies lack `fromProduct`** (dotty 3.9.0,
   `compiler/src/dotty/tools/dotc/typer/Synthesizer.scala:277`, `anonymousMirror`).
   - `inline def mk(p: Product): Some[Int] = summon[Mirror.ProductOf[Some[Int]]].fromProduct(p)`:
     each inlined copy of the anonymous mirror class calls a `fromProduct` it does not define.
   - Scala Native: "Unknown method `…$anon$1.fromProduct(scala.Product): scala.Some`" at link
     time; JVM: `NoSuchMethodError`.
   - Fix: give the inlined anonymous mirror classes their mirror members. VM and JVM: the copies
     keep the members our PostTyper step gave the inline body (`tests/jvm/inlinemirrors`).
   - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`, and with
     `--native --native-version 0.5.13` for Scala Native.

     ```scala
     import scala.deriving.Mirror

     inline def mk(p: Product): Some[Int] = summon[Mirror.ProductOf[Some[Int]]].fromProduct(p)

     @main def bug(): Unit = println(mk(Tuple1(1)))
     ```

   - **Expected**: `Some(1)`: the mirror builds a `Some` from the product.
   - **Observed**: the JVM fails with `java.lang.NoSuchMethodError: 'scala.Some
     bug$package$$anon$1.fromProduct(scala.Product)'`; Scala Native at link time with `Unknown method
     bug$package$$anon$1.fromProduct(scala.Product): scala.Some`. The VM and `scivolo-jvm` print
     `Some(1)`.
10. **A trait with an `extension` group has `NoInits` only when read from TASTy** (dotty 3.9.0,
    `compiler/src/dotty/tools/dotc/ast/TreeInfo.scala:485`, `defKind`).
    - `Namer` takes the flag from `untpd.bodyKind` of the unexpanded body, where `ExtMethods`
      counts as an initializer; `TreeUnpickler.indexStats` sees only methods and sets `NoInits`.
    - A class extending the trait calls its empty `$init$` when compiled with the trait, not
      against its TASTy: nativelib's `unsafe/package$` and `UnsafePackageCompat`.
    - Fix: `defKind` of `ExtMethods` as of its methods. Frontend: as dotty; `just lib-compile
      nativelib` lowers `UnsafePackageCompat` with `unsafe/package.scala` as one unit, as Scala
      Native's joint build does.
    - **Reproduce**: with `T.scala` and `C.scala` below:

      ```scala
      trait T:
        extension (i: Int) def twice: Int = i * 2
      ```

      ```scala
      class C extends T
      ```

      ```sh
      scala-cli compile --server=false --scala 3.9.0 -d joint T.scala C.scala
      scala-cli compile --server=false --scala 3.9.0 -d t T.scala
      scala-cli compile --server=false --scala 3.9.0 --classpath t -d sep C.scala
      javap -c -p -cp joint C | grep invoke
      javap -c -p -cp sep:t C | grep invoke
      ```

    - **Expected**: the same constructor of `C` in both runs: compiling `T` with `C` or reading it
      from TASTy does not change what `C` does.
    - **Observed**: the joint run's constructor has `invokestatic InterfaceMethod T.$init$:(LT;)V`;
      the separate run's has no such call. `scivolo-jvm` gives the same two results.
11. **`super[Q].m` of a `@targetName` member crashes `ResolveSuper`** (dotty 3.9.0,
    `compiler/src/dotty/tools/dotc/transform/ResolveSuper.scala:89`, `decomposeSuperName`).
    - Trait `P extends Q` with `@targetName("tn") def n` calling `P.super[Q].n` from a nested
      class: the accessor's target name `tn$super$Q` is a `SimpleName`, so neither case matches
      (`MatchError`).
    - Fix: decompose the target name's string. Frontend: compiles it, calling `Q`'s `tn`.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      import scala.annotation.targetName

      trait Q:
        @targetName("tn") def n: Int = 1

      trait P extends Q:
        @targetName("tn") override def n: Int = 2
        class Inner:
          def viaSuper: Int = P.super[Q].n

      class C extends P

      @main def bug(): Unit =
        val c = new C
        println((new c.Inner).viaSuper)
      ```

    - **Expected**: it compiles and prints `1`, the result of `Q`'s `n`.
    - **Observed**: dotty crashes in `resolveSuper`'s phase with `scala.MatchError: tn$super$Q (of
      class dotty.tools.dotc.core.Names$SimpleName)`. `scivolo-jvm`'s program prints `1`.
12. **`multiSpreads` crash on nested spreads and in inline expansions** (dotty 3.9.0,
    `compiler/src/dotty/tools/dotc/transform/PostTyper.scala:473,774`, `flattenSpreads`).
    - `f(f(1, xs*), xs*)`: the outer literal is flattened without transforming its elements, so
      the inner `<special-ops>.spread` reaches the backend (`SI-5604` assertion).
    - `inline def g(inline ys: List[Int]) = f(0, ys*, 9)` called as `g(next())`: the lifted
      `ev$N` is owned by the enclosing class, and `LambdaLift` finds no proxy for it.
    - Fix: transform the elements; lift with the owner of the expansion. Frontend: compiles both,
      evaluating each spread once, in order.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`, for each program:

      ```scala
      import scala.language.experimental.multiSpreads

      def f(xs: Int*): Int = xs.sum

      @main def bug(): Unit =
        val xs = List(1, 2)
        println(f(f(1, xs*), xs*))
      ```

      ```scala
      import scala.language.experimental.multiSpreads

      def f(xs: Int*): Int = xs.sum

      inline def g(inline ys: List[Int]): Int = f(0, ys*, 9)

      var calls = 0
      def next(): List[Int] =
        calls += 1
        List(calls)

      @main def bug(): Unit =
        println(g(next()))
        println(calls)
      ```

    - **Expected**: the first prints `7`; the second `10`, then `1`.
    - **Observed**: dotty crashes on both. First program: `java.lang.AssertionError: SI-5604: Cannot
      use package as value: This(Ident(<special-ops>))`. Second program:
      `java.lang.IllegalArgumentException: Could not find proxy for private val ev$2:
      scala.collection.immutable.List`, in `lambdaLift`'s phase. `scivolo-jvm`'s programs print `7`
      and `10`, `1`.
13. **Early returns from different stack heights within a `finally` fail verification** (dotty
    3.9.0, `compiler/src/dotty/tools/backend/jvm/BCodeBodyBuilder.scala:636`, `genReturn`).
    - `try g2(1, if c == 1 then return 5 else 2) + g3(1, 2, if c == 2 then return 6 else 3)
      finally log()`: both returns jump to the cleanup with the arguments loaded so far still on
      the stack, so its frame has two heights (`VerifyError`).
    - Fix: drop the stack before the jump, as `genAdaptAndSendToDest` does for labels. JVM
      backend: refuses the method.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      def log(): Unit = println("finally")
      def g2(a: Int, b: Int): Int = a + b
      def g3(a: Int, b: Int, c: Int): Int = a + b + c

      def m(c: Int): Int =
        try g2(1, if c == 1 then return 5 else 2) + g3(1, 2, if c == 2 then return 6 else 3)
        finally log()

      @main def bug(): Unit =
        println(m(0))
        println(m(1))
        println(m(2))
      ```

    - **Expected**: `finally`, `9`, `finally`, `5`, `finally`, `6`.
    - **Observed**: `java.lang.VerifyError: Inconsistent stackmap frames at branch target 45`, at
      `bug$package$.m(I)I @9: goto`, `Current frame's stack size doesn't match stackmap`.
      `scivolo-jvm` refuses it: `the JVM backend does not support method m: stack heights differ
      where control flow joins`.
14. **`break` out of `synchronized` leaves the monitor held** (dotty 3.9.0,
    `compiler/src/dotty/tools/dotc/transform/DropBreaks.scala`).
    - `boundary { lock.synchronized { if c then break(1); 2 } }`: the break becomes a labeled
      return that skips `monitorexit` (`IllegalMonitorStateException`); across a `try` it stays
      an exception.
    - Fix: keep the exception across `synchronized` as across `try`. Frontend: breaks throw.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      import scala.util.boundary
      import scala.util.boundary.break

      val lock = new Object

      def f(c: Boolean): Int =
        boundary:
          lock.synchronized:
            if c then break(1)
            2

      @main def bug(): Unit =
        println(f(false))
        println(f(true))
        println(Thread.holdsLock(lock))
      ```

    - **Expected**: `2`, `1`, `false`: leaving `synchronized` releases the monitor.
    - **Observed**: `2`, then `java.lang.IllegalMonitorStateException` at `bug$package$.f`.
      `scivolo-jvm`'s program prints `2`, `1`, `false`.
15. **`TastyPrinter` reads the payload of a constant as a Nat** (dotty 3.9.0 and 3.10.1,
    `compiler/src/dotty/tools/dotc/core/tasty/TastyPrinter.scala:197`, `printTree`).
    - The numeric constants but `CHARconst` carry a signed Int or LongInt; `printNat` prints a negative one wrong and
      fails on one above 31 bits as a nat (`Expected a 31-bit nat`), so a file with `1.0` or a
      case class's `hashCode` seed `0xcafebabe` (`case class P(a: Int, b: String)`) does not print.
    - Fix: `readLongInt` for those tags. `just jvm-tasty`: prints both sides with these constants
      cut to four bytes and compares the cut constants in full.
    - **Reproduce**: `scala-cli compile --server=false --scala 3.9.0 -d out bug.scala`, then for
      `V` in `3.9.0`, `3.10.1` and `F` in `P`, `Constants`, `Negative`:
      `coursier launch org.scala-lang:scala3-compiler_3:V -M
      dotty.tools.dotc.core.tasty.TastyPrinter -- out/F.tasty`.

      ```scala
      case class P(a: Int, b: String)

      object Constants:
        val d = 1.0

      object Negative:
        val i = -1
      ```

    - **Expected**: each file prints, with the constants' values (`INTconst -1` for `Negative`).
    - **Observed**, the same on 3.9.0 and 3.10.1: `P` fails with
      `dotty.tools.tasty.UnpickleException: Expected a 31-bit nat, got: 33470462654`, `Constants`
      with `Expected a 31-bit nat, got: 4607182418800017408`, and `Negative` prints `INTconst 127`.
      `just jvm-tasty bug.scala` prints `Constants.tasty: same`, `Negative.tasty: same`,
      `P.tasty: same`.
16. **`fromProduct` of an F-bounded case class throws** (dotty 3.9.0,
    `compiler/src/dotty/tools/dotc/transform/SyntheticMembers.scala`, `fromProductBody`).
    - `case class Node[T <: Ordered[T]](value: T)`: instantiating `T` from above falls back to
      its lower bound, `Nothing`, so `value$1.$asInstanceOf$[Nothing]` throws
      `ClassCastException: Cannot cast to scala.Nothing`.
    - Fix: instantiate it to its bound with itself a wildcard (`Ordered[?]`). VM and JVM: as
      dotty.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      import scala.deriving.Mirror

      case class V(i: Int) extends Ordered[V]:
        def compare(that: V): Int = i - that.i

      case class Node[T <: Ordered[T]](value: T)

      @main def bug(): Unit =
        println(summon[Mirror.ProductOf[Node[V]]].fromProduct(Tuple1(V(1))))
      ```

    - **Expected**: `Node(V(1))`.
    - **Observed**: `java.lang.ClassCastException: Cannot cast to scala.Nothing`, also from
      `scivolo-jvm`'s program and on the VM.
17. **`+=` on another object's `@static var` crashes the backend** (dotty 3.9.0).
    - `object Counter { @static var a: Int = 1 }` with `Counter.a += 5` elsewhere: `AssertionError:
      an unexpected type representation reached the compiler backend … NoType`;
      `Counter.a = Counter.a + 5` compiles.
    - VM and JVM: `{ qual; a = rhs }` for `qual.a = rhs` (`tests/jvm/staticassign`).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      import scala.annotation.static

      class Counter
      object Counter:
        @static var a: Int = 1

      @main def bug(): Unit =
        Counter.a += 5
        println(Counter.a)
      ```

    - **Expected**: `6`, what the program prints with `Counter.a = Counter.a + 5`.
    - **Observed**: dotty fails with `java.lang.AssertionError: an unexpected type representation
      reached the compiler backend while compiling bug.scala: NoType.` With the assignment it
      prints `6`. The VM and `scivolo-jvm` print `6`.
18. **A bridge's closure of more than 22 context parameters is a `Function1`** (dotty 3.9.0,
    `compiler/src/dotty/tools/dotc/transform/Bridges.scala`, `etaExpand`).
    - `def mega: Mega[Int]` overriding an abstract one, `Mega` a context function of 23
      parameters: the bridge returns a closure of the erased `(Object[])` method, a `Function1`
      where callers expect a `FunctionXXL` (`ClassCastException`).
    - Fix: give the closure the type `FunctionXXL`. VM and JVM: do so (`tests/jvm/contextxxl`).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      type I = Int
      type Mega[R] = (I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I, I) ?=> R

      trait A[T]:
        def mega: Mega[T]

      class B extends A[Int]:
        def mega: Mega[Int] = 42

      @main def bug(): Unit =
        given Int = 1
        val a: A[Int] = new B
        println(a.mega)
      ```

    - **Expected**: `42`.
    - **Observed**: `java.lang.ClassCastException: class B$$Lambda/0x0000008801093f90 cannot be cast
      to class scala.runtime.FunctionXXL`. The VM and `scivolo-jvm` print `42`.
19. **Generic signatures flatten one context function result** (dotty 3.9.0,
    `compiler/src/dotty/tools/backend/jvm/GenericSignatures.scala`, `collectMethodParams`).
    - It adds the parameters of one `ContextFunctionN` result to every method's signature, whether
      erasure flattened none (`h(I)Lscala/Function1;` signed `(ILjava/lang/String;)I`) or two.
    - Fix: follow `ContextResultCount`. JVM: as dotty.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      abstract class Sigs:
        def twoResults(i: Int): String ?=> Long ?=> Int = summon[String].length + i
        def deferred(i: Int): String ?=> Int

      @main def bug(): Unit =
        for m <- classOf[Sigs].getDeclaredMethods.sortBy(_.getName) do
          println(m.toString + "\n  generic: " + m.toGenericString)
      ```

    - **Expected**: each generic signature has the parameters and result of its descriptor.
    - **Observed**, from dotty and `scivolo-jvm`'s program alike:

      ```text
      public abstract scala.Function1 Sigs.deferred(int)
        generic: public abstract int Sigs.deferred(int,java.lang.String)
      public int Sigs.twoResults(int,java.lang.String,long)
        generic: public scala.Function1<java.lang.Object, java.lang.Object> Sigs.twoResults(int,java.lang.String)
      ```
20. **A shadowed class type parameter named through an alias keeps its name** (dotty 3.9.0,
    `compiler/src/dotty/tools/backend/jvm/GenericSignatures.scala:582`, `collectUsedTypeParams`).
    - `class Sigs[A] { type Elem = A; def m[A](a: A, e: Elem): A = a }`: `foreachPart` does not
      dealias `Elem`, so the method's `A` is not renamed, and `e`, signed after dealiasing, names
      the method's `A`: `<A:Ljava/lang/Object;>(TA;TA;)TA;`.
    - Fix: dealias the parts. JVM: `<A1:Ljava/lang/Object;>(TA1;TA;)TA1;`.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      class Sigs[A]:
        type Elem = A
        def m[A](a: A, e: Elem): A = a

      @main def bug(): Unit =
        val m = classOf[Sigs[?]].getDeclaredMethods.find(_.getName == "m").get
        println(m.toGenericString)
        println(m.getTypeParameters.toList)
        println(m.getGenericParameterTypes.toList)
      ```

    - **Expected**: `e` names the class's `A`, not the method's, so the method's parameter is
      renamed: `public <A1> A1 Sigs.m(A1,A)`.
    - **Observed**: `public <A> A Sigs.m(A,A)`, `List(A)`, `List(A, A)`. `scivolo-jvm`'s program
      prints `public <A1> A1 Sigs.m(A1,A)`, `List(A1)`, `List(A1, A)`.
21. **A generic signature's `void` result disagrees with the descriptor** (dotty 3.9.0,
    `compiler/src/dotty/tools/backend/jvm/GenericSignatures.scala:189`, `methodResultSig`).
    - It writes `V` when the result's `typeSymbol` is `Unit`, which follows method type parameter
      bounds but not aliases: `def f[B <: Unit](b: B): B` (descriptor result `BoxedUnit`) is signed
      `…V`, `type U = Unit; def g(x: List[Int]): U` (descriptor result `V`) `…BoxedUnit;`.
    - A Java caller compiled against either links the signature's erasure: `NoSuchMethodError`.
    - Fix: `V` exactly when the descriptor's result is `V`. JVM: does so.
    - **Reproduce**: with `bug.scala` and `Caller.java` below, first
      `scala-cli run --server=false --scala 3.9.0 bug.scala`, then, with the jar of `ref/libs`:

      ```scala
      class S:
        type U = Unit
        def f[B <: Unit](b: B): B = b
        def g(x: List[Int]): U = ()

      @main def bug(): Unit =
        for m <- classOf[S].getDeclaredMethods.sortBy(_.getName) do
          println(m.getName + ": erased " + m.getReturnType.getName + ", generic " + m.getGenericReturnType.getTypeName)
      ```

      ```java
      public class Caller {
        public static void main(String[] args) {
          S s = new S();
          try {
            s.f(scala.runtime.BoxedUnit.UNIT);
            System.out.println("f ok");
          } catch (NoSuchMethodError e) {
            System.out.println(e);
          }
          try {
            s.g(null);
            System.out.println("g ok");
          } catch (NoSuchMethodError e) {
            System.out.println(e);
          }
        }
      }
      ```

      ```sh
      scala-cli compile --server=false --scala 3.9.0 -d out bug.scala
      javac -cp out:scala-library-3.9.0.jar -d j Caller.java
      java -cp j:out:scala-library-3.9.0.jar Caller
      ```

    - **Expected**: each signature's result erases to the descriptor's, so `Caller` prints `f ok`,
      `g ok`.
    - **Observed**: `bug` prints `f: erased scala.runtime.BoxedUnit, generic void` and `g: erased
      void, generic scala.runtime.BoxedUnit`. `Caller` prints `java.lang.NoSuchMethodError: 'void
      S.f(scala.runtime.BoxedUnit)'` and `java.lang.NoSuchMethodError: 'scala.runtime.BoxedUnit
      S.g(scala.collection.immutable.List)'`. With `scivolo-jvm`'s classes, `bug` prints `f: erased
      scala.runtime.BoxedUnit, generic B` and `g: erased void, generic void`, `Caller` `f ok`, `g ok`.
22. **A pattern-bound type constructor applied keeps its bounds as supertype** (dotty 3.9.0,
    `compiler/src/dotty/tools/dotc/core/Types.scala:4742`, `AppliedType.superType`).
    - `def t1[Exp[_, _], T](x: L[Exp, T]): T = x match { case ap: Ap[e, a, b] => … }` where
      `Ap[E[_, _], A, B] extends L[E, E[A, B]]`: the pattern's GADT inference computes the cached
      supertype of `e[a, b]` as `Any` (`e <: [_, _] =>> Any`); `indexPattern` then makes `e` an
      alias of `Exp`, but the cache is valid for the whole period.
    - `val z: e[a, b] = 42; z` compiles (`Int <: Any`, the cached supertype), and
      `t1[Function1, Int => String](Ap())(3)` throws `ClassCastException`; `e[b, a]`, not cached,
      is refused.
    - `val f: Exp[a, b] = ap.x` (`ap.x: e[a, b]`) gets a GADT cast to `ap.x & Exp[a, b]`, as
      `c.first` in `gadt-TypeSafeLambda`; erasure drops it.
    - Fix: mark the supertype of an application of a pattern-bound type provisional. Frontend:
      the supertype from the current info: refuses `z`, no cast.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`; the second program,
      showing the cast, with `scala-cli compile --server=false --scala 3.9.0 bug.scala`.

      ```scala
      sealed trait L[E[_, _], T]
      case class Ap[E[_, _], A, B]() extends L[E, E[A, B]]

      def t1[Exp[_, _], T](x: L[Exp, T]): T = x match
        case ap: Ap[e, a, b] =>
          val z: e[a, b] = 42
          z

      @main def bug(): Unit =
        println(t1[Function1, Int => String](Ap())(3))
      ```

      ```scala
      //> using options -Vprint:typer

      sealed trait L[E[_, _], T]
      case class Ap[E[_, _], A, B](x: E[A, B]) extends L[E, E[A, B]]

      def t1[Exp[_, _], T](x: L[Exp, T]): Any = x match
        case ap: Ap[e, a, b] =>
          val f: Exp[a, b] = ap.x
          f
      ```

    - **Expected**: the first program is refused: `e` is an alias of `Exp` there, and `42` is no
      `Exp[a, b]`, as dotty itself reports for `e[b, a]`.
    - **Observed**: the first program compiles and fails at run time with
      `java.lang.ClassCastException: class java.lang.Integer cannot be cast to class
      scala.Function1`. With `val z: e[b, a] = 42` and `???` in place of `z`, dotty reports `Found:
      (42 : Int)`, `Required: e[b, a]`. The second program prints `val f: Exp[a, b] =
      ap.x.$asInstanceOf[((ap.x : e[a, b]) & Any & Exp[a, b]) @uncheckedStable]`. `scivolo-jvm`
      refuses `val z` in both forms (`the typer does not support adaptation dotty may make`) and compiles the
      second program without its `using` line.
23. **A negated character literal of a Java source is a positive constant** (dotty 3.9.0,
    `compiler/src/dotty/tools/dotc/parsing/JavaParsers.scala:1094`, `tryConstant`).
    - `CHARLIT` ignores the `-` read before it: `static final int N = -'a';` in a Java source of
      the run gets type `97` while javac stores `-97`.
    - A Scala `J.N` is inlined as `97`.
    - Fix: no constant for a negated character. Frontend: does so, `J.N` reads the field.
    - **Reproduce**: with `J.java` and `bug.scala` below, `scala-cli run --scala 3.9.0 .`, which
      uses the build server: it compiles the Java file too.

      ```java
      public class J {
        public static final int N = -'a';
      }
      ```

      ```scala
      @main def bug(): Unit =
        println(J.N)
        println(classOf[J].getField("N").get(null))
      ```

    - **Expected**: `-97` twice: javac stores `-97`.
    - **Observed**: `97`, then `-97`. `target/release/scivolo-jvm -d out bug.scala J.java` gives a
      program printing `-97` twice.
24. **A default getter of a repeated method re-evaluates the prefix** (dotty 3.9.0,
    `compiler/src/dotty/tools/dotc/typer/Applications.scala:589`, `needLiftFun`).
    - `needLiftFun` counts the repeated argument as one for a fixed parameter, so
      `obj().h(xs = "o", a = 2)` with `def h(a: Int = 7, b: String = "b", xs: String*)` types
      `obj().h$default$2` before the reordering lifts `obj()`: `obj()` runs twice, where SLS
      6.6.1 evaluates the prefix once.
    - Fix: count the fixed parameters' arguments only. Frontend: evaluates `obj()` once.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      class O:
        def h(a: Int = 7, b: String = "b", xs: String*): String = s"$a $b ${xs.mkString(",")}"

      def obj(): O =
        println("obj()")
        new O

      @main def bug(): Unit =
        println(obj().h(xs = "o", a = 2))
      ```

    - **Expected**: `obj()` once, then `2 b o` (SLS 6.6.1).
    - **Observed**: `obj()`, `obj()`, `2 b o`. `scivolo-jvm`'s program prints `obj()`, `2 b o`.
25. **A named array spread beside a default argument throws `ClassCastException`** (dotty 3.9.0,
    `compiler/src/dotty/tools/dotc/typer/EtaExpansion.scala`, `LiftComplex`).
    - `k(xs = Array("x", "y")*)` with `def k(n: Int = 1, xs: String*)` lifts the argument to
      `val xs$2: String* = Array(...)*`; the `val` erases to `Seq` and holds the array, so the
      program fails at run time. A `Seq` spread works.
    - Fix: wrap the array when lifting. Frontend: prints `1 x,y`
      (`tests/jvm/namedarrayspread`).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      def k(n: Int = 1, xs: String*): String = s"$n ${xs.mkString(",")}"

      @main def bug(): Unit =
        println(k(xs = Array("x", "y")*))
      ```

    - **Expected**: `1 x,y`, as with a `Seq` spread.
    - **Observed**: `java.lang.ClassCastException: class [Ljava.lang.String; cannot be cast to class
      scala.collection.immutable.Seq`. `scivolo-jvm`'s program prints `1 x,y`.
26. **A Scala 2 method on `Array[T]` with `T <: Comparable[...]` is called with the wrong
    descriptor** (dotty 3.9.0, `compiler/src/dotty/tools/dotc/core/TypeErasure.scala`,
    `isGenericArrayElement`).
    - Scala 2.13 erases `Array[T]` to `Object` when `T`'s bound is `java.lang.Comparable[...]`
      (`T <: java.io.Serializable` too); dotty's Scala 2 erasure takes `Comparable` as deriving from
      `Object` and calls `([Ljava/lang/Comparable;)I`.
    - Fix: treat the bound as Scala 2 does. `scivolo-jvm` calls the same descriptor as dotty.
    - **Reproduce**: `scala-cli --power package --library --server=false -S 2.13.16 Lib.scala -o lib.jar`,
      then `scala-cli run --server=false --scala 3.9.0 --jar lib.jar bug.scala`

      ```scala
      // Lib.scala
      package p
      class Arrs { def cmp[T <: Comparable[String]](xs: Array[T]): Int = xs.length }
      ```

      ```scala
      // bug.scala
      @main def bug(): Unit = println(new p.Arrs().cmp(Array("s")))
      ```

    - **Expected**: `1`.
    - **Observed**: `java.lang.NoSuchMethodError: 'int p.Arrs.cmp(java.lang.Comparable[])'`; the
      same with `scivolo-jvm`'s program.
27. **A `val` of type `Unit` of a Scala 2 trait is called with the wrong descriptor** (dotty 3.9.0,
    `compiler/src/dotty/tools/dotc/core/TypeErasure.scala`).
    - Scala 2.13 erases the trait's getter to `u()V`; dotty erases it to `u()Lscala/runtime/BoxedUnit;`,
      implements only that in a class extending the trait and calls it through the trait type.
    - Fix: erase the getter of a Scala 2 `Unit` value to `()V`. `scivolo-jvm` refuses the program
      (linking guard, `tests/jvm/scala2/mixins/effect.scala`).
    - **Reproduce**: `scala-cli --power package --library --server=false -S 2.13.16 Lib.scala -o lib.jar`,
      then `scala-cli run --server=false --scala 3.9.0 --jar lib.jar bug.scala`

      ```scala
      // Lib.scala
      package p
      trait Units { val u: Unit = println("init") }
      ```

      ```scala
      // bug.scala
      class C extends p.Units

      @main def bug(): Unit =
        val t: p.Units = new C
        println(t.u)
      ```

    - **Expected**: `init`, then `()`.
    - **Observed**: `init`, then `java.lang.NoSuchMethodError: 'scala.runtime.BoxedUnit p.Units.u()'`;
      `scivolo-jvm --cp lib.jar` refuses it: "Scala 2 member `p.Units.u` of a jar: erased as
      `u()Lscala/runtime/BoxedUnit;`, not in the class file `p/Units`".
28. **A `@static` field of a Scala class does not link on Scala.js** (dotty 3.9.0 `-scalajs`,
    `compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala`, `genMethodWithCurrentLocalNameScope`).
    - The `<clinit>` that `MoveStatics` makes to initialize the field becomes a static method of
      the class, not a static constructor; the linker's IR checker rejects it. `scivolo-js`
      refuses `@static` fields (`tests/js/refused/staticfields.scala`).
    - **Reproduce**: `just js-dotty-check NAME Bug` with `bug.scala` in `tests/js/NAME/`
      (dotty's IR of it, linked by scala-js-ld 1.22.0 with `-c`)

      ```scala
      import scala.annotation.static

      class Bug
      object Bug:
        @static val base: Int = "abcd".length
        def main(args: Array[String]): Unit = println(base)
      ```

    - **Expected**: `4`.
    - **Observed**: `bug.scala(5:27:MethodDef): a member can have a static constructor name iff it is
      in the static constructor namespace` and `The non JS class Bug cannot have a class
      initializer`; linking fails (`LinkingException: There were 3 ClassDef checking errors`).
29. **A `try` of a value class's `this` crashes the backend** (dotty 3.9.0).
    - In a method of a value class, `try this catch ...` of the class's type keeps the type
      `ErasedValueType` after `Erasure`; `GenBCode` asserts on it.
    - VM and JVM: the branches unboxed, the `try` of the underlying type (`tests/jvm/valueclasstry`).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      class Span(val coords: Long) extends AnyVal:
        def guarded(that: Span): Span =
          try this
          catch case _: Throwable => that

      @main def bug(): Unit =
        println(Span(5L).guarded(Span(1L)).coords)
      ```

    - **Expected**: `5`.
    - **Observed**: dotty fails with `java.lang.AssertionError: an unexpected type representation
      reached the compiler backend while compiling bug.scala: ErasedValueType(TypeRef(ThisType(
      TypeRef(NoPrefix,module class <empty>)),class Span),TypeRef(ThisType(TypeRef(NoPrefix,module
      class scala)),class Long)).` The VM and `scivolo-jvm` print `5`.
30. **`new Array[F[Int]](n)` of a higher-kinded type parameter crashes the backend** (dotty 3.9.0).
    - `Array[F[Int]]` erases to `Object` (`isGenericArrayElement`); creating one with its
      `ClassTag` crashes `GenBCode`.
    - VM and JVM: compiled as `scala.runtime.Arrays.newGenericArray[F[Int]](n)`, as for a generic
      element; print `2` (case 3). Refused without a `ClassTag[F[Int]]` in scope, whose synthesized
      tag would make an `Object[]`.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`; also with
      `--native --native-version 0.5.13`.

      ```scala
      import scala.reflect.ClassTag

      def make[F[_]](n: Int)(using ClassTag[F[Int]]): Array[F[Int]] = new Array[F[Int]](n)

      @main def bug(): Unit =
        println(make[List](2).length)
      ```

    - **Expected**: `2`.
    - **Observed**: dotty fails during phase `genBCode` with `java.lang.ClassCastException: class
      dotty.tools.backend.jvm.ClassBType cannot be cast to class
      dotty.tools.backend.jvm.ArrayBType`; Scala Native fails too. The VM and `scivolo-jvm`
      print `2` (`tests/jvm/hkarraynew`).
31. **A trait's call of `Object`'s protected `clone` does not link** (dotty 3.9.0).
    - `clone()` in a concrete method of a trait is emitted as `invokeinterface` of the trait's
      `clone`, which no interface declares; Scala 2.13.16 refuses it ("Implementation restriction:
      trait Copies accesses protected method clone inside a concrete trait method").
    - JVM: as dotty (`tests/programs/protectedaccess`, `.jvm.check`); VM: as Scala Native.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`; also with
      `--native --native-version 0.5.13`, and with `--scala 2.13.16`.

      ```scala
      trait Copies extends Cloneable { def copy(): Object = clone() }
      class Sheep extends Copies

      object bug {
        def main(args: Array[String]): Unit =
          println(new Sheep().copy().getClass.getName)
      }
      ```

    - **Expected**: `Sheep`, or a compile error as in Scala 2.
    - **Observed**: on the JVM dotty and `scivolo-jvm` fail with `java.lang.NoSuchMethodError:
      'java.lang.Object Copies.clone()'`; Scala Native prints `Sheep`, as the VM runs
      `tests/programs/protectedaccess`; Scala 2.13.16 refuses it.
32. **An outer test inside an object compares with that object, not the pattern's prefix**
    (dotty 3.9.0).
    - `PatternMatcher`'s outer test builds the prefix `other.O` with `tpd.ref`, which takes the
      `this` of `O`'s class whenever the match is inside it, whatever the prefix.
    - Ours takes the class's `this` only for an object selected on a `this` or a package
      (`an_outer_test_against_another_instance_s_object_loads_that_object_in_the_object_s_class`).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`; also with
      `--native --native-version 0.5.13`.

      ```scala
      class C {
        object O {
          class I
          val i = new I
          def test(other: C): String = (other.O.i: Any) match {
            case _: other.O.I => "match"
            case _ => "no"
          }
        }
      }

      object bug {
        def main(args: Array[String]): Unit = {
          val c = new C
          println(c.O.test(c))
          println(c.O.test(new C))
        }
      }
      ```

    - **Expected**: `match` twice: `other.O.i` is an `other.O.I`.
    - **Observed**: dotty on the JVM and Scala Native print `match`, then `no`; our lowering
      (`just lower-run bug.scala bug`) prints `match` twice.
33. **`@JSExport` of a class whose constructor has default arguments crashes PrepJSInterop**
    (dotty 3.9.0, Scala.js 1.22.0).
    - `genExportDefaultGetter` looks for the constructor's default getters in the enclosing
      object, which does not hold them, and asserts.
    - `scivolo-js` refuses the export (`tests/js/refused/exportctordefaults.scala`).
    - **Reproduce**: `scala-cli compile --server=false --scala 3.9.0 --js --js-version 1.22.0 bug.scala`

      ```scala
      import scala.scalajs.js.annotation.*

      object Outer {
        @JSExport
        class Inner(val x: Int = 1)
      }
      ```

    - **Expected**: it compiles; JS calls `Outer.Inner()` with `x` 1.
    - **Observed**: dotty fails with `java.lang.AssertionError: assertion failed: Cannot find
      default getter for param 0 of constructor Inner`.
34. **A `val` of a value class in a non-native JS class is stored unboxed and read boxed**
    (dotty 3.9.0, Scala.js 1.22.0).
    - The field holds the underlying value (its type at `elimErasedValueType` is erased), while
      `c.v` from Scala unboxes it as an instance of the value class.
    - `scivolo-js` writes the same IR.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 --js --js-version 1.22.0 bug.scala`

      ```scala
      import scala.scalajs.js

      class Meter(val v: Double) extends AnyVal

      class C extends js.Object {
        val m: Meter = new Meter(1)
      }

      object Main {
        def main(args: Array[String]): Unit = println(new C().m.v)
      }
      ```

    - **Expected**: `1`.
    - **Observed**: `UndefinedBehaviorError: java.lang.ClassCastException: number(1) cannot be
      cast to Meter`.
35. **A type pattern of an inner or local JS class breaks the class at run time**
    (dotty 3.9.0, Scala.js 1.22.0).
    - `case _: In` loads the constructor of `In` without its class captures, as a static JS
      class; `x.isInstanceOf[In]` works. A local JS class fails alike, and so does
      `x.isInstanceOf[AA]` through `type AA = In`, which `ExplicitJSClasses` does not dealias.
    - `scivolo-js` refuses the patterns (`tests/js/refused/jsclassinnermatch.scala`,
      `jsclasslocalmatch.scala`); it dealiases `AA` and tests against the class value of `In`.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 --js --js-version 1.22.0 bug.scala`

      ```scala
      import scala.scalajs.js

      class Box {
        class In extends js.Object
        def test(x: Any): Boolean = x match {
          case _: In => true
          case _     => false
        }
      }

      object Main {
        def main(args: Array[String]): Unit = {
          val b = new Box
          println(b.test(new b.In))
        }
      }
      ```

    - **Expected**: `true`.
    - **Observed**: `TypeError: Class extends value undefined is not a constructor or null` at
      `class $b_LBox$In extends $superClass`.
36. **Auto-tupling is decided on the members before an extension is tried** (dotty 3.9.0).
    - `Typer.adapt1` tuples the arguments if all members are unary (`needsTupledDual`); the
      extension tried after them is resolved with the tuple, so `b.flip("a", "b")` and
      `flip(b)("a", "b")` differ, although the reference rewrites one into the other.
    - Ours resolves the extension with the arguments as written; for the program below it differs
      from dotty in meaning (case 3; `tests/jvm/extensiontupling`, on the VM and the JVM).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      class Box:
        def flip(x: Int): String = s"member $x"
        def flip(x: Boolean): String = s"member $x"

      extension (b: Box)
        def flip(d: Any): String = s"extension $d"
        def flip(s: String, t: String): String = s"extension $s$t"

      @main def bug(): Unit =
        val b = Box()
        println(b.flip("a", "b"))
        println(flip(b)("a", "b"))
      ```

    - **Expected**: `extension ab` twice (ours).
    - **Observed**: `extension (a,b)`, then `extension ab`; with `flip(d: Double)` instead of
      `flip(d: Any)`: `[E007] Found: (String, String) Required: Double` at 11:17.
37. **No extension is tried if an argument mismatches the member inside the argument**
    (dotty 3.9.0).
    - `FunProto.hasInnerErrors` counts the mismatch of `"a"` against `Int` inside `Some("a")` as
      an error of the argument itself, and `tryWithImplicitOnQualifier` gives up on
      `hasErrorArg`. Dotty accepts the same call with the argument in a `val`, and
      scala/scala3#20335 (fixed by #23212, "Try extensions for arguments with type mismatch
      error") made the fallback intended for arguments that mismatch the member.
    - Ours tries the extension (case 3; `tests/jvm/nestedmismatchviews`, one and two parameters,
      on the VM and the JVM).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      class Box(val n: Int):
        def flip(x: Option[Int]): String = s"member $x"
      extension (b: Box) def flip(x: Option[String]): String = s"extension $x"
      @main def flip = println(Box(1).flip(Some("a")))
      ```

    - **Expected**: `extension Some(a)` (ours), as dotty prints for `val o = Some("a")` and
      `println(Box(1).flip(o))`.
    - **Observed**: `[E007] Found: ("a" : String) Required: Int` at 4:42; the same with a second
      parameter (`flip(x: Option[Int], y: Int)`, extension `flip(x: Option[String], y: String)`,
      `Box(1).flip(Some("a"), "b")`).
38. **A dependent result selected from a union argument is typed as type bounds**
    (dotty 3.9.0).
    - `safeSubstParam` skolemizes the argument's type `Inv[A1] | Inv[A2]`; `argForParam` returns
      bounds for a non-variant parameter of an `|` prefix, which become the type of the call.
    - Ours types `hs` as `Int` (case 3; `tests/jvm/unionargresults`, on the VM and the JVM).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      object IfArg {
        class Inv[A](val a: A)
        def inv(x: Inv[?]) = x.a
        def main(args: Array[String]): Unit = {
          val hs = inv(if (args.isEmpty) Inv(9) else Inv(10))
          println(List(hs))
        }
      }
      ```

    - **Expected**: `List(9)` (ours), `hs: Int`.
    - **Observed**: compiler crash, `java.lang.AssertionError: assertion failed` at
      `OrderingConstraint.replace(OrderingConstraint.scala:682)`; with `println(hs)` it prints
      `9`, and `-Vprint:typer` shows `val hs:  >: Int <: Int`.
39. **A self reference in a named super constructor argument out of order is not reported**
    (dotty 3.9.0, `CheckNoSuperThis`).
    - Named arguments out of order lift into a block before the call, whose `Apply` pattern
      `CheckNoSuperThis` does not match; in order, `bug.v` is an error.
    - Scala Native prints `av`. The VM refuses the program
      (`self_references_in_super_constructor_arguments_are_refused_where_dotty_rejects_them`).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      class Base(val a: String, val b: String)

      object bug extends Base(b = bug.v, a = "a") {
        def v: String = "v"
        def main(args: Array[String]): Unit = println(a + b)
      }
      ```

    - **Expected**: error `super constructor cannot be passed a self reference bug.v unless
      parameter is declared by-name`, as for `Base(bug.v, "a")`.
    - **Observed**: compiles; `java.lang.VerifyError: Bad type on operand stack` in
      `bug$.<init>()V`: `Type uninitializedThis (current frame, stack[0]) is not assignable to
      'bug$'`.
40. **A view on the qualifier is searched with arguments typed for the member that does not
    apply** (dotty 3.9.0).
    - `FunProto.cacheTypedArg` keeps each argument typed against the first member's parameter
      type: `1` against `Long` is `1L`, an `if` of strings against `T <: AnyVal` is `StringOps`.
      `tryInsertImplicitOnQualifier` searches the view with these and finds none. The reference
      (Implicit Conversions, case 3) converts `e.m(args)` to `v(e).m(args)` when no member of
      `e` is applicable; dotty accepts `A.toB(A()).p(1, "s")` written out, and the call with
      the argument in a `val`. A sibling of entry 37.
    - Ours finds the view and applies `B.p` (case 3; `tests/jvm/viewargretyped`, on the VM and
      the JVM).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      import scala.language.implicitConversions

      class A:
        def p(x: Long, y: Int): String = "A.p"

      class B:
        def p(x: Int, y: String): String = s"B.p $x $y"

      object A:
        implicit def toB(a: A): B = B()

      val c = true

      @main def num(): Unit =
        println(A().p(1, "s"))
        println(A().p(if c then 1 else 2, "s"))
      ```

    - **Expected**: `B.p 1 s` twice (ours).
    - **Observed**: `[E007] Found: ("s" : String) Required: Int` at 15:19 and at 16:36.
45. **A JUnit test class nested in a class fails `-scalajs` with an internal error** (dotty
    3.9.0).
    - `JUnitBootstrappers.genNewInstance` calls `New(testClass.typeRef, Nil)`, but after
      `ExplicitOuter` the inner class's constructor takes the outer instance; `TypeAssigner`
      reports the arity mismatch of that `Apply` as the compile error.
    - Ours refuses the class: `a JUnit test class nested in a class or trait`
      (`tests/js/refused/junitnested.scala`).
    - **Reproduce**: `scala-cli compile --server=false -S 3.9.0 --js --js-version 1.22.0 bug.scala`

      ```scala
      //> using dep org.scala-js:scalajs-junit-test-runtime_2.13:1.22.0
      import org.junit.Test

      class Holder {
        class InnerTests {
          @Test def inner(): Unit = ()
        }
      }
      ```

    - **Expected**: a user-facing error that a test class cannot be an inner class, or none.
    - **Observed**: `wrong number of arguments at repeatableAnnotations for ($outer: Holder):
      Holder.this.InnerTests: (InnerTests#<init> : ($outer: Holder): Holder.this.InnerTests),
      expected: 1, found: 0`.

46. **A default argument of a JS class in a local class crashes the backend** (dotty 3.9.0,
    Scala.js 1.22.0, `JSExportsGen.genCallDefaultGetter`).
    - The default getter lives in the companion of `In`, an object of the local class `Out`;
      the backend reaches it through exactly one capture of `In`'s JS constructor, which a JS
      class of a local class does not have, and asserts.
    - `scivolo-js` refuses it (`tests/js/refused/jsclasslocalinnerdefaults.scala`).
    - **Reproduce**: `scala-cli compile --server=false --scala 3.9.0 --js --js-version 1.22.0 bug.scala`

      ```scala
      import scala.scalajs.js

      object Main {
        def nested(): Any = {
          class Out {
            class In(val x: Int = 5) extends js.Object
          }
          val o = new Out
          new o.In()
        }

        def main(args: Array[String]): Unit =
          println(nested().asInstanceOf[js.Dynamic].x)
      }
      ```

    - **Expected**: `5`.
    - **Observed**: `java.lang.AssertionError: assertion failed: expected exactly one capture` at
      `JSExportsGen.genCallDefaultGetter(JSExportsGen.scala:743)`.

47. **Two type pattern variables share the projection of their F-bound** (dotty 3.9.0,
    `Typer.typedAppliedTypeTree`'s `tparamBounds`).
    - `case x: Ord[t]` bounds `t <: Ord[Ord[?]#T]`; `Ord[?]#T` is one type for every scrutinee,
      so a value of one `Ord` class passes as the argument of another's.
    - The own frontend types it as dotty does and fails the same way.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      trait Ord[T <: Ord[T]]:
        def self: T
        def less(o: T): Boolean

      class I3(val v: Int) extends Ord[I3]:
        def self: I3 = this
        def less(o: I3): Boolean = v < o.v

      class J(val s: String) extends Ord[J]:
        def self: J = this
        def less(o: J): Boolean = s < o.s

      def n(a: Any, b: Any): Boolean = (a, b) match
        case (x: Ord[t], y: Ord[u]) => x.self.less(y.self.self)
        case _ => false

      @main def bug(): Unit = println(n(I3(4), J("a")))
      ```

    - **Expected**: a type error: `y.self.self` is no `t`.
    - **Observed**: compiles; `java.lang.ClassCastException: class J cannot be cast to class I3`
      at `I3.less`.

48. **A SAM lambda with an array and a by-name parameter crashes `ExpandSAMs`** (dotty 3.9.0,
    `ExpandSAMs.transformBlock`).
    - The wrapper that `needsArrayAdaptation` adds casts each argument whose type is not `=:=` the
      lambda's parameter type; a by-name parameter's reference is not `=:=` its `=> Int`, and the
      cast to `=> Int` asserts.
    - Ours casts only arguments of another parameter type and runs it (JVM, VM, Scala.js).
    - **Reproduce**: `scala-cli compile --server=false --scala 3.9.0 bug.scala` (also with
      `--js --js-version 1.22.0`)

      ```scala
      abstract class ByName { def f(a: Array[AnyRef], b: => Int): Any }

      object Test:
        def byName(b: ByName) = b.f(Array[AnyRef]("n"), { println("forced"); 7 })

        def main(args: Array[String]): Unit =
          println(byName((x: Array[? >: AnyRef], b) => (x.length, b, b)))
      ```

    - **Expected**: `forced`, `forced`, `(1,7,7)`.
    - **Observed**: `java.lang.AssertionError: assertion failed: bad cast: b.asInstanceOf[=> Int]`
      at `ExpandSAMs.transformBlock(ExpandSAMs.scala:96)`.

49. **`+=` on a `var` of a package object binds the package object to a value of a class that
    does not exist** (dotty 3.9.0, `Applications.typedApply`'s op-assignment, through
    `LiftComplex.liftAssigned`).
    - `pa.po.counter += 1` becomes `val $1$: pa.po.type = pa.po; $1$.counter = $1$.counter + 1`
      (`-Xprint:typer`); the backend erases `pa.po.type` to a class `pa/po`, and the module class
      is `pa/po/package$`.
    - Ours refuses (scivolo-jvm: `the JVM backend does not support Ident on the JVM` at 9:4).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 VarPlus.scala`

      ```scala
      package pa {
        package object po {
          var counter: Int = 0
        }
      }

      object VarPlus {
        def main(args: Array[String]): Unit = {
          pa.po.counter += 1
          println(pa.po.counter)
        }
      }
      ```

    - **Expected**: `1`.
    - **Observed**: the backend warns `mocking up superclass for module class po`; at runtime
      `java.lang.NoClassDefFoundError: pa/po` at `VarPlus$.main(VarPlus.scala:9)`.

50. **A refinement with conflicting bounds is accepted, which casts any type to any other**
    (dotty 3.9.0).
    - `x: N { type F >: String <: Int }` makes `String <: x.F <: Int`; `c(null)` passes the check.
    - Ours refuses (`the typer does not support type member with conflicting bounds` at 3:18).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 Conflict2.scala`

      ```scala
      trait N { type F }

      def c(x: N { type F >: String <: Int }): Int = (("s": x.F): Int)

      @main def Conflict2(): Unit = println(c(null))
      ```

    - **Expected**: a type error: the bounds of `F` conflict (`String` does not conform to `Int`).
    - **Observed**: compiles; `java.lang.ClassCastException: class java.lang.String cannot be cast
      to class java.lang.Integer` at `BoxesRunTime.unboxToInt`, from `Conflict2$package$.c`.
51. **`Class.getInterfaces` lists every trait of the linearization** (nativelib `Class.scala`,
    tools `Metadata.interfaces`; dotty `tests/run/redundantParents.scala`).
    - The JDK lists the interfaces a class names directly, without those its superclass or
      another of them implements; Scala Native returns its `interfaces` table, which holds every
      trait for `isAssignableFrom` (`checkHasTrait`), also those of superclasses, sorted by
      mangled name, so shorter names first (0.5.12: by type id).
    - The VM fills the table as Scala Native's code generator does, so it prints the same.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 --native --native-version 0.5.13 bug.scala`

      ```scala
      trait T1
      trait T2 extends T1
      trait Abc
      class C1 extends T2
      class C2 extends C1 with Abc

      @main def bug(): Unit =
        println(classOf[C1].getInterfaces.toList)
        println(classOf[C2].getInterfaces.toList)
      ```

    - **Expected**: `List(interface T2)`, `List(interface Abc)`, as on the JVM.
    - **Observed**: `List(interface T1, interface T2)`,
      `List(interface T1, interface T2, interface Abc)`; the VM prints the same.

51. **Aliases cyclic through type arguments crash the compiler** (dotty 3.9.0,
    `VarianceChecker.Validator.apply`, which follows `TypeAlias` without a cycle guard).
    - `checkNonCyclic` lets `D.T = Option[A.T]` through as an F-bounded cycle, because it is
      nested in an argument; the variance check then expands `A.T` without end.
    - Without `object Test` dotty reports "Recursion limit exceeded" at each alias (1:16, …).
    - Ours refuses (`the typer does not support variance check of an alias expanding to itself`
      at 1:16).
    - **Reproduce**: `scala-cli compile --server=false --scala 3.9.0 Cyc.scala`

      ```scala
      object A { type T = (B.T, C.T) }
      object B { type T = D.T }
      object C { type T = D.T }
      object D { type T = Option[A.T] }
      object Test {
        def f(x: A.T) = x._1.isEmpty
        def main(args: Array[String]): Unit = println(2)
      }
      ```

    - **Expected**: a compile error (an illegal cyclic type reference, or the recursion limit).
    - **Observed**: `Exception in thread "main" java.lang.StackOverflowError`, "Compilation failed".
52. **A field of a JS class named by a `js.Symbol` fails at runtime** (Scala.js linker 1.22.0,
    `linker/shared/src/main/scala/org/scalajs/linker/analyzer/Infos.scala`,
    `InfoGenerator.genReferencedFieldClasses`: `case _: JSFieldDef => // Nothing to do.`).
    - dotty's IR is right: `val [mod:Names$.prop()]: int`, set as `this[mod:Names$.prop()] = 1`
      in the constructor. The analyzer does not traverse the name tree of a `JSFieldDef`, so it
      never reaches the getter `Names$.prop()`, which the emitter still calls in `defineProperty`.
      Methods named by a `js.Symbol` work. Ours writes the same IR (`tests/js/jsnamesymbols`
      covers methods only).
    - **Reproduce**: `scala-cli --power run --server=false -S 3.9.0 --js --js-version 1.22.0 bug.scala`

      ```scala
      import scala.scalajs.js
      import scala.scalajs.js.annotation.*

      object Names {
        val prop = js.Symbol("prop")
      }

      class K extends js.Object {
        @JSName(Names.prop) val x: Int = 1
      }

      object Main {
        def main(args: Array[String]): Unit = {
          println(new K().x)
        }
      }
      ```

    - **Expected**: `1`.
    - **Observed**: node fails in `new $b_LK` with `TypeError: $n(...).prop__sjs_js_Symbol is not
      a function`: the linked `main.js` has no method `prop__sjs_js_Symbol`. The same with `object
      K extends js.Object`, with a `var`, and with `Names.prop` also used in `main`.
53. **A type test of another instance's object inside that object tests `this`** (dotty 3.9.0,
    `tpd.ref`: a module whose class contains `ctx.owner` becomes `This` of that class, whatever
    its prefix).
    - Inside `object P` of `class Inner`, `x.isInstanceOf[o.P.type]` erases to `x eq this`
      instead of `x eq o.P()`. Ours tests `o.P()` (case 3); for `P.type` both test `this`.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      class Inner {
        object P {
          def other(x: Any, o: Inner) = x.isInstanceOf[o.P.type]
        }
      }

      @main def bug(): Unit =
        val a = new Inner
        val b = new Inner
        println(s"${a.P.other(b.P, b)} ${a.P.other(a.P, b)}")
      ```

    - **Expected**: `true false`; the JVM backend and the VM print it.
    - **Observed**: `false true`.
54. **Which `CanEqual` given a search takes depends on unrelated code** (dotty 3.9.0,
    `Implicits.rank`: the first success of a coherent search, tried in the order
    `implicitMembers` gives, a hash order over name-table offsets; scala/scala3#27660).
    - For `CanEqual[Vector[Int], R]` both `canEqualSeqs` (`R = Vector[Nothing]`) and
      `canEqualSeq` (`R = Vector[Int]`) fit; an unrelated `val u = 1` flips dotty's choice. Ours
      takes the first in declaration order, `canEqualSeqs` (ADR 0151, case 3).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      class Show[A](val name: String)
      given ints: Show[Vector[Int]] = Show("Vector[Int]")
      given nothings: Show[Vector[Nothing]] = Show("Vector[Nothing]")

      def name[T, R](t: T, r: R)(using CanEqual[T, R], Show[R]): String = summon[Show[R]].name

      @main def bug =
        val u = 1
        println(name(Vector(1), Vector.empty))
      ```

    - **Expected**: the same result with and without `val u = 1`; ours prints `Vector[Nothing]`.
    - **Observed**: without `val u = 1` dotty prints `Vector[Nothing]`; with it, it reports
      `Ambiguous given instances: both given instance ints and given instance nothings match
      type Show[Vector[A]]`.
55. **A default argument of an export inherited from a library trait is not applied** (dotty
    3.9.0, Scala.js 1.22.0, `hasDefaultParams` of an exporter read from TASTy).
    - The JS method `pad` of a class mixing in the trait takes `n` as given; called without it,
      `undefined` is cast to `int`. `scivolo-js` writes the same IR (`tests/js/jsexportslibrary`
      calls `pad` with both arguments).
    - **Reproduce**: `scala-cli --power compile -S 3.9.0 --js --js-version 1.22.0 --server=false
      -d lib lib.scala`, then `scala-cli --power run -S 3.9.0 --js --js-version 1.22.0
      --server=false --jar lib bug.scala`, with

      ```scala
      // lib.scala
      package exportslib
      import scala.scalajs.js.annotation.*
      trait Named {
        @JSExport
        def pad(s: String, n: Int = 2): String = s * n
      }
      ```

      ```scala
      // bug.scala
      import scala.scalajs.js
      class Plain extends exportslib.Named
      object Main {
        def main(args: Array[String]): Unit =
          println((new Plain).asInstanceOf[js.Dynamic].pad("ab"))
      }
      ```

    - **Expected**: `abab`.
    - **Observed**: `UndefinedBehaviorError: java.lang.ClassCastException: undefined cannot be
      cast to java.lang.Integer`.
56. **A JS class passing its parameter on to a JS parent's `val` fails at run time** (dotty
    3.9.0 `ParamForwarding`, Scala.js linker 1.22.0 and 1.23.0).
    - `class C(a: Int) extends P(a)` with `class P(val a: Int) extends js.Object`: dotty reads
      `a` as `super(constructorOf[P])::this["a"]`, a JS super property, which JS does not find
      on `P`'s prototype (the field is on the instance); the linker's `$resolveSuperRef` then
      calls `Object.getPrototyeOf` (sic), `TypeError: getPrototypeOf is not a function`. A local
      or inner parent fails earlier, as below. `scivolo-js` keeps the parameter's field in JS
      classes and prints the expected output (#541, case 3; `tests/js/users/paramforwarding`).
    - **Reproduce**: `scala-cli --power run -S 3.9.0 --js --js-version 1.22.0 --server=false bug.scala`

      ```scala
      import scala.scalajs.js

      object Main {
        def main(args: Array[String]): Unit = {
          class Local(val c: Int) extends js.Object
          class LocalSub(c: Int) extends Local(c) {
            def thrice(): Int = c * 3
          }
          println(new LocalSub(5).thrice())
        }
      }
      ```

    - **Expected**: `15`.
    - **Observed**: `TypeError: Class extends value undefined is not a constructor or null`.
57. **A class of an object extending an inner JS class of its value fails at run time** (dotty
    3.9.0, Scala.js 1.22.0).
    - `scivolo-js` refuses it (`tests/js/refused/jsstaticextendsinner.scala`, #542): Scala.js IR
      has no static class with a nested JS superclass.
    - **Reproduce**: as 56, with `tests/js/refused/jsstaticextendsinner.scala` but its first line.
    - **Expected**: `8`.
    - **Observed**: `TypeError: Class extends value undefined is not a constructor or null`.
58. **A doubly nested F-bounded wildcard argument loops in `&` simplification** (dotty 3.9.0,
    `TypeComparer.distributeAnd`).
    - The denotation of `nn.N` asks for itself, without end also with `-Xss1g`: `argDenot`
      (`hiBound & rebase(...)`) -> `glb` -> `distributeAnd` -> `glbArgs` -> `singletonInterval`
      -> `isSingleton` -> `dealias` -> `nn.N.info`. `-source future` switches `distributeAnd`
      off (`enablesDistributeAnd`); dotty then types `node[Node[nn.N]](nn.child)` and prints
      `node`. Ours types that tree also without the option (case 3, #567;
      `nested_fbounded_wildcard_types_as_dotty_under_source_future`).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`; with
      `-O -source -O future` it compiles.

      ```scala
      trait Node[+N <: Node[N]]:
        type Child <: N
        def child: Child
      class L extends Node[L]:
        type Child = L
        def child: L = this
      def node[N <: Node[N]](n: N): String = "node"
      def node(n: Any): String = "any"
      def nested(nn: Node[? <: Node[? <: Node[?]]]): String = node(nn.child)
      @main def Test = println(nested(L()))
      ```

    - **Expected**: `node`.
    - **Observed**: `Recursion limit exceeded` at 10:56, recurring `subtype nn.N <:< Node[?]`.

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

  - `tests/pos/gadt-TypeSafeLambda`: `c.first` without dotty's cast (Upstream bugs to report, 22).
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
Results:

| Outcome | Programs |
|---|---:|
| passed | 337 |
| type errors (Scala Native APIs) | 16 |
| typer refused | 3 |
| **total** | **356** |

- **Dotty's JVM output (`.jvm.check`):** `bottomarrays`, `universaljoins`, `exprforms` (array
  class names), `classtags` (`ClassTag` of a nested array), `staticinit` (object initialization
  order), `unitarrays` (`Array[Unit]` elements), `enumerations` (`Enumeration` names a value by
  reflection on getters, and a `private val` has none: `<Invalid enum: no field for #20>`);
  `closuretypes` throws `SecurityException` (a package named `java.*`), `matchtypearrays`
  `ClassCastException` (`Array[Any](a, a).asInstanceOf[Array[A]]`), `protectedaccess`
  `NoSuchMethodError` (Upstream bugs to report, 31).
- **Scala Native APIs:** 16 programs import `scala.scalanative`, which the JVM build has not; they
  get dotty's error (`value scalanative is not a member of scala`), as dotty does on the JVM; the
  report lists them as `frontend crashed`. The typer refuses `Ni26stackalloc` and `ptrassign`
  (assignment through a Scala Native pointer, `assignment to a non-variable`) and `lastrefusals`
  (`ambiguous implicit conversions`).

`just jvm-check-report` compiles each program of `tests/programs` and `tests/jvm` with scala-cli
3.9.0 (`-sourceroot` the repository, as `scivolo-jvm` names sources in pickled quotes) and with
`scivolo-jvm`, and compares their class files as `just jvm-check` does (#221); report and rows
under tmp/jvm-check. Results:

| Outcome | Programs |
|---|---:|
| same | 507 |
| differ | 18 |
| scalac failed | 36 |
| ours failed | 1 |
| skipped | 10 |

- **Upstream bug (case 3):** `inlinemirrors`, the anonymous mirror lacking `fromProduct` (Upstream
  bugs to report, 9); `namedarrayspread`, the lifted array spread that dotty casts to `Seq`
  (Upstream bugs to report, 25); `contextxxl`, the bridge's `Function1` closure of more than 22
  context parameters cast to `FunctionXXL`, and its `$deserializeLambda$` (Upstream bugs to
  report, 18).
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
- **Scalac failed:** Scala Native APIs, and tests that compile against fixtures or class files of
  their own.
- **Differences open, not accepted:**
  - line numbers: the captured `this` of a multi-line lambda of more than 22 parameters
    (`functionsxxl`), `TBouterthis`, `superargs2`;
  - members and signatures: the by-name result in a `$superArg$` method's signature and the
    `EnclosingMethod` of anonymous classes in super arguments (`localclasses2`), an `$adapted`
    closure (`calleeclosures`), the closure parameters of `primitivecasts`, generic signatures of
    synthetic fields (`namedtuples`);
  - trait methods of classes in a package `java.*`, which the JVM does not load (`closuretypes`);
  - not yet sorted: `canequalgivens`, `extensiontupling`,
    `keptliteralviews`, `requireconsterrors`, `shapelessgeneric`, `valthistype`.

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

`just programs-js` (fast mode) passes 282 of the 341 test programs that do not import
`scala.scalanative`; 35 print otherwise, 6 crash and 12 do not link, each as dotty `-scalajs`'s
own build prints, links or crashes; 4 are refused by the Scala.js backend (`@static` fields), 2 by
the typer. `just dotty-js-report` (fast mode,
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
them in one run, and compares each TASTy file with that build's. The files that differ do so
mostly in type sharing (case 1, as in **Quote type sharing** above): dotty writes a type again
where it is another object. A package's reference read from TASTy (the package's `termRef`), the
qualifier of an import or a path written in the source and the package's `this` are three objects,
all pickled `TERMREFpkg`; a reference through an import or a written path names its symbol, one
read from TASTy or through its owner's `this` its name (`designatorFor`); an implicit-scope
companion is reached through its class's prefix. Ours tells apart only the package's `this` from
its reference and a reference by name from one by symbol. Both read back as the same types. Other
differences left: an inline call's expansions share the parts of the inline body no parameter
changes (`SHAREDterm` to the first expansion; ours copies them). javalib's and clib's files
differ in sharing only; the checked-in `libs/javalib-tasty-0.5.13.jar` is ours (`just javalib-tasty`).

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

`just aot-src-all`: 308 of 318 test programs build from source with `scivolo-aot`
and pass.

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
