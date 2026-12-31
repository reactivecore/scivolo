# Upstream bugs to report

Bugs of dotty, Scala Native and Scala.js, the evidence for case 3 of CLAUDE.md (Differences from
dotty). An id is stable: an entry keeps it when it is fixed, a new one takes the next free number.
41–44 are unused; 51b is the second entry 51. Status as the entries say. Each entry says, as run,
whether scivolo has the bug (**scivolo**) and whether the upstream side reproduces (**Checked**).
An entry that does not follow the id before it starts after a line `<!-- -->`: Markdown would
number it on.

| Id | Project | Status | scivolo |
|---|---|---|---|
| 1–3 | Scala Native | fixed in 0.5.13 | no |
| 4, 5 | Scala Native | not reported | no |
| 6 | Scala Native | not reported | yes (#1094) |
| 7 | dotty | not reported; not shown to be a bug (text only) | n/a |
| 8 | dotty | not reported | n/a |
| 9 | dotty | not reported | no |
| 10 | dotty | not reported; not a bug: no observable effect | n/a |
| 11–14 | dotty | not reported | no |
| 15 | dotty | not reported | n/a |
| 16 | dotty | not reported | no |
| 17, 18 | dotty | not reported | no |
| 19 | dotty | not reported | yes (#1092) |
| 20–27 | dotty | not reported | no |
| 28 | dotty, Scala.js | not reported | no |
| 29, 30 | dotty | not reported | no |
| 31 | dotty | not reported | no |
| 32 | dotty | not reported | no |
| 33 | dotty, Scala.js | not reported | no |
| 34 | dotty, Scala.js | not reported | yes (#1089) |
| 35 | dotty, Scala.js | not reported | no |
| 36 | dotty | not reported | no |
| 37 | dotty | not reported; related: scala/scala3#20335, fixed by scala/scala3#23212 | no |
| 38–40 | dotty | not reported | no |
| 45, 46 | dotty, Scala.js | not reported | no |
| 47 | dotty | not reported | no |
| 48 | dotty | not reported | no |
| 49 | dotty | fixed in 3.10.1 | no |
| 50 | dotty | not reported | no |
| 51 | Scala Native | not reported | partly (#1093) |
| 51b | dotty | not reported | no |
| 52 | Scala.js (linker) | not reported | yes (#1090) |
| 53 | dotty | not reported | no |
| 54 | dotty | scala/scala3#27660 | no |
| 55 | dotty, Scala.js | not reported | yes (#1091) |
| 56, 57 | dotty, Scala.js | not reported | no |
| 58 | dotty | not reported | no |
| 59 | dotty, Scala Native | not reported | no |
| 60 | dotty | not reported | no |
| 61 | dotty | scala/scala3#19833 | no |
| 62 | dotty | not reported; related: scala/scala3#25204 | no |
| 63 | dotty | not reported | no |
| 64 | dotty | scala/scala3#27009 | no |
| 65 | dotty | scala/scala3#20245 | no |
| 66 | dotty | not reported, not sure it is a bug; related: scala/scala3#11153 | no |
| 67–75 | dotty | not reported | no |
| 76 | Scala Native | scala-native/scala-native#5699, fixed by #5709, not released | no |
| 77 | Scala Native | fixed by scala-native/scala-native#5709, not released | no |
| 78–80 | Scala Native | not reported | no |
| 81 | Scala Native | fixed by scala-native/scala-native#5417, not released | no |
| 82 | Scala Native | fixed by scala-native/scala-native#5416, not released | no |
| 83–87 | Scala Native | not reported | no |
| 88–91 | dotty | not reported | no |
| 92 | dotty | not reported | yes (#1099) |
| 93 | Scala Native | not reported | no |
| 94 | Scala Native | not reported | no |
| 99 | Scala Native | not reported | no |
| 100 | dotty | not reported | no |
| 101 | dotty | not reported | no |
| 102 | dotty | not reported | no |
| 103 | dotty | not reported | no |
| 107 | dotty | not reported | no |
| 113 | Scala Native | not reported | yes (#1217) |
| 119, 120 | dotty | not reported | no |
| 121, 122 | dotty | not reported | no |
| 135 | dotty | not reported | no |
| 137 | dotty | not reported | no |
| 146 | dotty | not reported | no |
| 150 | dotty | scala/scala3#25245, fixed by scala/scala3#26307 in 3.10.0 | no |
| 152 | dotty | not reported; related: scala/scala3#26969 | no |
| 154 | dotty | not reported | no |
| 155 | dotty | not reported | no |
| 169 | dotty | not reported | no |
| 171 | dotty | not reported | no |
| 173 | dotty | not reported | no |
| 174 | dotty | not reported | no |
| 181 | dotty | not reported | no |
| 182 | dotty | not reported | no |
| 183 | dotty | not reported | yes (#1370) |
| 184 | dotty | not reported | no |
| 187, 188, 193, 194 | dotty | not reported | no |
| 200, 201 | dotty | not reported | no |
| 204–208 | dotty | not reported | no |
| 210 | dotty | not reported | no |
| 212, 213 | dotty | not reported | no |
| 214–224 | dotty | not reported | no |

Found through the VM, not yet reported. Locations are in Scala Native v0.5.13 (`ref/scala-native`).
The VM fixes javalib bugs in its library overlay (`overlay/src`, ADR 0009).

Each **Reproduce** runs in an empty directory holding the files shown. Results are from Scala
3.9.0, Scala Native 0.5.13, scala-cli 1.14.0 and OpenJDK 21 on macOS arm64. Our results come from
the release binaries, run from the repository root:

- JVM: `target/release/scivolo-jvm -d out bug.scala`, then
  `java -Xverify:all -cp out:ref/libs/scala-library-3.9.0.jar bug`.
- VM: `target/release/scivolo bug.scala`.
- Executables (aot): `target/release/scivolo-aot -o bug --main bug DIR`, `DIR` holding the files,
  then `./bug`.
- Scala.js: `just js-link FILE MAIN`, then `node tmp/js/NAME/js/main.js`.

**Checked** reruns the entry's **Reproduce** upstream, one program per run.

1. **`LinkedTransferQueue.remove` reads `null.next`** (javalib): fixed in Scala Native 0.5.13,
   whose `q.remove("b")` on a queue without `b` returns `false`.
   - **Checked**: 2026-12-18, fixed: `val q = new java.util.concurrent.LinkedTransferQueue[String]();
     q.add("a"); println(q.remove("b")); println(q.remove("a"))` in a `@main def bug()` prints
     `false`, `true` with `--native --native-version 0.5.13`.
   - **scivolo**: no — the VM and the JVM print `false`, `true`.
2. **`ForkJoinPool.helpAsyncBlocker` fails on other threads** (javalib): fixed in Scala Native
   0.5.13, whose `SubmissionPublisher.offer` from the main thread returns `-1` on timeout.
   - **Checked**: 2026-12-18, fixed: with the program below, Scala Native 0.5.13 prints `-1`.

     ```scala
     import java.util.concurrent.*

     @main def bug(): Unit =
       val p = new SubmissionPublisher[Integer](ForkJoinPool.commonPool(), 1)
       p.subscribe(new Flow.Subscriber[Integer]:
         def onSubscribe(s: Flow.Subscription): Unit = ()
         def onNext(i: Integer): Unit = ()
         def onError(t: Throwable): Unit = ()
         def onComplete(): Unit = ()
       )
       Thread.sleep(100)
       val results = (1 to 4).map(i => p.offer(Integer.valueOf(i), 50, TimeUnit.MILLISECONDS, null))
       println(results.last)
     ```

   - **scivolo**: no — the VM and the JVM print `-1`.
3. **`HashSet.containsAll`'s lambda throws** (javalib): fixed in Scala Native 0.5.13, whose
   `containsAll(Arrays.asList("a"))` returns `true`.
   - **Checked**: 2026-12-18, fixed: `val s = new java.util.HashSet[String](); s.add("a");
     println(s.containsAll(java.util.Arrays.asList("a")))` in a `@main def bug()` prints `true`
     with `--native --native-version 0.5.13`.
   - **scivolo**: no — the VM and the JVM print `true`.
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
     scala.Function1.apply$mcJJ$sp(long): long at Function1.scala:71`.
   - **Checked**: 2026-12-18, reproduces.
   - **scivolo**: no — the VM, the JVM and an executable print `4`.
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
     forwarder the method of the same name in the object.`
   - **Checked**: 2026-12-18, reproduces.
   - **scivolo**: no — the VM, the JVM and an executable print `foo`.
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
     file has four lines.
   - **Checked**: 2026-12-18, reproduces: `@ O.scala:2:76`.
   - **scivolo**: yes — `target/release/scivolo-lower A.scala O.scala low`, then
     `target/release/scivolo-nir-dump --debug low/O.nir`, gives `@ O.scala:2:76` too; #1094.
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
   - **Observed**: `Added by -language:experimental.experimental.erasedDefinitions`.
   - **Checked**: 2026-12-18, reproduces; not shown to be a bug as case 3 demands: only the text of
     the annotation differs, no program behaves otherwise, no upstream report.
   - **scivolo**: not applicable — not shown to be a bug; `scivolo-jvm` writes dotty's text.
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
   - **Checked**: 2026-12-18, reproduces for `tasty-extractors-1` (3 lines differ, as above); the
     other three not rerun.
   - **scivolo**: not applicable — a bug of dotty's test data, not of a compiler.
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
     bug$package$$anon$1.fromProduct(scala.Product): scala.Some`.
   - The sum sibling, `ordinal` of a sealed trait local to the inline body: `scala-cli run
     --server=false --scala 3.9.0 M.scala` warns E197 ("New anonymous class definition will be
     duplicated at each inline site").

     ```scala
     import scala.deriving.Mirror
     object M {
       inline def ordinals: String = {
         sealed trait U
         object X extends U
         object Y extends U
         val m = summon[Mirror.SumOf[U]]
         s"${m.ordinal(Y)} ${m.ordinal(X)}"
       }
       def main(args: Array[String]): Unit = println(ordinals)
     }
     ```

     **Expected**: `1 0`, the ordinals of `Y` and `X` in definition order. **Observed**: the JVM
     fails with `java.lang.NoSuchMethodError: 'int M$$anon$1.ordinal(M$U$1)'`.
   - **Checked**: 2026-12-18, reproduces, both programs (the first also on Scala Native).
   - **scivolo**: no — the VM and the JVM print `Some(1)` and `1 0`.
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
      the separate run's has no such call.
    - **Checked**: 2026-12-18, reproduces; not a bug as case 3 demands: the extra call runs an
      empty `$init$`, so no program behaves otherwise, and there is no upstream report.
    - **scivolo**: not applicable — not a bug; `scivolo-jvm` gives the same two results.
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
      class dotty.tools.dotc.core.Names$SimpleName)`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the VM and the JVM print `1`.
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
      scala.collection.immutable.List`, in `lambdaLift`'s phase.
    - **Checked**: 2026-12-18, reproduces, both programs.
    - **scivolo**: no — the VM and the JVM print `7`, and `10`, `1`.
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
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the VM prints `finally`, `9`, `finally`, `5`, `finally`, `6`;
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
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the VM and the JVM print `2`, `1`, `false`.
15. **`TastyPrinter` reads the payload of a constant as a Nat** (dotty 3.9.0 and 3.10.1,
    `compiler/src/dotty/tools/dotc/core/tasty/TastyPrinter.scala:197`, `printTree`).
    - The numeric constants but `CHARconst` carry a signed Int or LongInt; `printNat` prints a negative one wrong and
      fails on one above 31 bits as a nat (`Expected a 31-bit nat`), so a file with `1.0` or a
      case class's `hashCode` seed `0xcafebabe` (`case class P(a: Int, b: String)`) does not print.
    - Fix: `readLongInt` for those tags. `just jvm-tasty`: prints the files that differ with these
      constants cut to four bytes; its comparison reads them in full.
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
    - **Checked**: 2026-12-18, reproduces on 3.9.0 and 3.10.1.
    - **scivolo**: not applicable — a bug of dotty's TASTy printer, which we do not port; `just
      jvm-tasty bug.scala` reads the files in full and prints `Constants.tasty: same`,
      `Negative.tasty: same`, `P.tasty: same`.
16. **`fromProduct` of an F-bounded case class throws** (dotty 3.9.0,
    `compiler/src/dotty/tools/dotc/transform/SyntheticMembers.scala`, `fromProductBody`).
    - `case class Node[T <: Ordered[T]](value: T)`: instantiating `T` from above falls back to
      its lower bound, `Nothing`, so `value$1.$asInstanceOf$[Nothing]` throws
      `ClassCastException: Cannot cast to scala.Nothing`.
    - Fix: instantiate it to its bound with itself a wildcard (`Ordered[?]`).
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
    - **Observed**: `java.lang.ClassCastException: Cannot cast to scala.Nothing`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the JVM and the VM print `Node(V(1))`: `T` is instantiated to `Ordered[?]`
      (`tests/jvm/fboundedfromproduct`, a case 3 difference in `fromProduct`'s cast).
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
      prints `6`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the VM and the JVM print `6`.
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
      to class scala.runtime.FunctionXXL`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the VM and the JVM print `42`.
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
    - **Observed**:

      ```text
      public abstract scala.Function1 Sigs.deferred(int)
        generic: public abstract int Sigs.deferred(int,java.lang.String)
      public int Sigs.twoResults(int,java.lang.String,long)
        generic: public scala.Function1<java.lang.Object, java.lang.Object> Sigs.twoResults(int,java.lang.String)
      ```

    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: yes — `scivolo-jvm`'s program prints the same; #1092. The VM: not applicable,
      Scala Native has no generic signatures (nor `getDeclaredMethods`).
20. **A shadowed class type parameter named through an alias keeps its name** (dotty 3.9.0,
    `compiler/src/dotty/tools/backend/jvm/GenericSignatures.scala:582`, `collectUsedTypeParams`).
    - `class Sigs[A] { type Elem = A; def m[A](a: A, e: Elem): A = a }`: `foreachPart` does not
      dealias `Elem`, so the method's `A` is not renamed, and `e`, signed after dealiasing, names
      the method's `A`: `<A:Ljava/lang/Object;>(TA;TA;)TA;`. Likewise through an opaque alias
      of the class (`opaque type O = A; def m[A](a: A, o: O): A`), which erasure signs as `A`.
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
    - **Observed**: `public <A> A Sigs.m(A,A)`, `List(A)`, `List(A, A)`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — `scivolo-jvm`'s program prints `public <A1> A1 Sigs.m(A1,A)`, `List(A1)`,
      `List(A1, A)`. The VM: not applicable, no generic signatures.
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
      S.g(scala.collection.immutable.List)'`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — with `scivolo-jvm`'s classes, `bug` prints `f: erased
      scala.runtime.BoxedUnit, generic B` and `g: erased void, generic void`, `Caller` `f ok`,
      `g ok`. The VM: not applicable, no generic signatures.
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
      ap.x.$asInstanceOf[((ap.x : e[a, b]) & Any & Exp[a, b]) @uncheckedStable]`.
    - **Checked**: 2026-12-18, reproduces (first program: the `ClassCastException`; second: the
      cast).
    - **scivolo**: no — the JVM and the VM refuse `val z` (`the typer does not support adaptation
      dotty may make` at 6:21); `scivolo-jvm` compiles the second program without its `using` line.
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
    - **Observed**: `97`, then `-97`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — `target/release/scivolo-jvm -d out bug.scala J.java` gives a program
      printing `-97` twice. The VM: not applicable, it compiles no Java sources.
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
    - **Observed**: `obj()`, `obj()`, `2 b o`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the VM and the JVM print `obj()`, `2 b o`.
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
      scala.collection.immutable.Seq`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the VM and the JVM print `1 x,y`.
26. **A Scala 2 method on `Array[T]` with `T <: Comparable[...]` is called with the wrong
    descriptor** (dotty 3.9.0, `compiler/src/dotty/tools/dotc/core/TypeErasure.scala`,
    `isGenericArrayElement`).
    - Scala 2.13 erases `Array[T]` to `Object` when `T`'s bound is `java.lang.Comparable[...]`
      (`T <: java.io.Serializable` too); dotty's Scala 2 erasure takes `Comparable` as deriving from
      `Object` and calls `([Ljava/lang/Comparable;)I`.
    - Fix: treat the bound as Scala 2 does.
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
    - **Observed**: `java.lang.NoSuchMethodError: 'int p.Arrs.cmp(java.lang.Comparable[])'`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — `scivolo-jvm --cp lib.jar` refuses it (linking guard): "Scala 2 member
      `p.Arrs.cmp` of a jar: erased as `cmp([Ljava/lang/Comparable;)I`, not in the class file
      `p/Arrs`". The VM: not applicable, it reads no JVM jars.
27. **A `val` of type `Unit` of a Scala 2 trait is called with the wrong descriptor** (dotty 3.9.0,
    `compiler/src/dotty/tools/dotc/core/TypeErasure.scala`).
    - Scala 2.13 erases the trait's getter to `u()V`; dotty erases it to `u()Lscala/runtime/BoxedUnit;`,
      implements only that in a class extending the trait and calls it through the trait type.
    - Fix: erase the getter of a Scala 2 `Unit` value to `()V`.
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
    - **Observed**: `init`, then `java.lang.NoSuchMethodError: 'scala.runtime.BoxedUnit p.Units.u()'`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — `scivolo-jvm --cp lib.jar` refuses it (linking guard,
      `tests/jvm/scala2/mixins/effect.scala`): "Scala 2 member `p.Units.u` of a jar: erased as
      `u()Lscala/runtime/BoxedUnit;`, not in the class file `p/Units`". The VM: not applicable, it
      reads no JVM jars.
28. **A `@static` field of a Scala class does not link on Scala.js** (dotty 3.9.0 `-scalajs`,
    `compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala`, `genMethodWithCurrentLocalNameScope`).
    - The `<clinit>` that `MoveStatics` makes to initialize the field becomes a static method of
      the class, not a static constructor; the linker's IR checker rejects it.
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
    - **Checked**: 2026-12-18, reproduces (`just js-fixture` and the linker with `-c`). Linked
      without `-c` by `scala-cli run --js`, the program prints `undefined`.
    - **scivolo**: no — `scivolo-js` refuses it (`tests/js/refused/staticfields.scala`): `the
      Scala.js backend does not support a @static field on Scala.js` at 5:14.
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
      class scala)),class Long)).`
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the VM and the JVM print `5`.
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
      dotty.tools.backend.jvm.ArrayBType`; Scala Native fails too.
    - **Checked**: 2026-12-18, reproduces on the JVM and Scala Native.
    - **scivolo**: no — the VM and the JVM print `2` (`tests/jvm/hkarraynew`).
31. **A trait's call of `Object`'s protected `clone` does not link** (dotty 3.9.0).
    - `clone()` in a concrete method of a trait is emitted as `invokeinterface` of the trait's
      `clone`, which no interface declares; Scala 2.13.16 refuses it ("Implementation restriction:
      trait Copies accesses protected method clone inside a concrete trait method").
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
    - **Observed**: on the JVM dotty fails with `java.lang.NoSuchMethodError: 'java.lang.Object
      Copies.clone()'`; Scala Native prints `Sheep`; Scala 2.13.16 refuses it.
    - **Checked**: 2026-12-18, reproduces, also on Scala Native and Scala 2.13.16.
    - **scivolo**: no — `scivolo-jvm` refuses the call, as Scala 2.13.16 does (`the JVM backend
      does not support a call of Object's protected method in a concrete trait method on the
      JVM`); the VM prints `Sheep`, as Scala Native (`tests/vm/traitclone`).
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
    - **Observed**: dotty on the JVM and Scala Native print `match`, then `no`.
    - **Checked**: 2026-12-18, reproduces on the JVM and Scala Native.
    - **scivolo**: no — the VM and the JVM print `match` twice.
33. **`@JSExport` of a class whose constructor has default arguments crashes PrepJSInterop**
    (dotty 3.9.0, Scala.js 1.22.0).
    - `genExportDefaultGetter` looks for the constructor's default getters in the enclosing
      object, which does not hold them, and asserts.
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
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — `scivolo-js` refuses the export (`tests/js/refused/exportctordefaults.scala`):
      `the typer does not support a @JSExport of a constructor with default arguments on Scala.js`.
34. **A `val` of a value class in a non-native JS class is stored unboxed and read boxed**
    (dotty 3.9.0, Scala.js 1.22.0).
    - The field holds the underlying value (its type at `elimErasedValueType` is erased), while
      `c.v` from Scala unboxes it as an instance of the value class.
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
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: yes — `scivolo-js` writes the same IR, and node fails with the same error;
      #1089.
35. **A type pattern of an inner or local JS class breaks the class at run time**
    (dotty 3.9.0, Scala.js 1.22.0).
    - `case _: In` loads the constructor of `In` without its class captures, as a static JS
      class; `x.isInstanceOf[In]` works. A local JS class fails alike, and so does
      `x.isInstanceOf[AA]` through `type AA = In`, which `ExplicitJSClasses` does not dealias.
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
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — `scivolo-js` refuses the pattern: `the Scala.js backend does not support a
      nested JS class on Scala.js` at 6:9 (`tests/js/refused/jsclassinnermatch.scala`,
      `jsclasslocalmatch.scala`); it dealiases `AA` and tests against the class value of `In`.
36. **Auto-tupling is decided on the members before an extension is tried** (dotty 3.9.0).
    - `Typer.adapt1` tuples the arguments if all members are unary (`needsTupledDual`); the
      extension tried after them is resolved with the tuple, so `b.flip("a", "b")` and
      `flip(b)("a", "b")` differ, although the reference rewrites one into the other.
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
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the VM and the JVM resolve the extension with the arguments as written
      and print `extension ab` twice (case 3; `tests/jvm/extensiontupling`).
37. **No extension is tried if an argument mismatches the member inside the argument**
    (dotty 3.9.0).
    - `FunProto.hasInnerErrors` counts the mismatch of `"a"` against `Int` inside `Some("a")` as
      an error of the argument itself, and `tryWithImplicitOnQualifier` gives up on
      `hasErrorArg`. Dotty accepts the same call with the argument in a `val`, and
      scala/scala3#20335 (fixed by #23212, "Try extensions for arguments with type mismatch
      error") made the fallback intended for arguments that mismatch the member.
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
    - **Checked**: 2026-12-18, reproduces (one parameter).
    - **scivolo**: no — the VM and the JVM try the extension and print `extension Some(a)` (case 3;
      `tests/jvm/nestedmismatchviews`, one and two parameters).
38. **A dependent result selected from a union argument is typed as type bounds**
    (dotty 3.9.0).
    - `safeSubstParam` skolemizes the argument's type `Inv[A1] | Inv[A2]`; `argForParam` returns
      bounds for a non-variant parameter of an `|` prefix, which become the type of the call.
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
    - **Checked**: 2026-12-18, reproduces (the crash).
    - **scivolo**: no — the VM and the JVM type `hs` as `Int` and print `List(9)` (case 3;
      `tests/jvm/unionargresults`).
39. **A self reference in a named super constructor argument out of order is not reported**
    (dotty 3.9.0, `CheckNoSuperThis`).
    - Named arguments out of order lift into a block before the call, whose `Apply` pattern
      `CheckNoSuperThis` does not match; in order, `bug.v` is an error.
    - Scala Native prints `av`.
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
    - **Checked**: 2026-12-18, reproduces on the JVM.
    - **scivolo**: no — the VM and the JVM refuse it: `the lowering does not support a self
      reference in a super constructor argument not declared by-name` at 3:32
      (`self_references_in_super_constructor_arguments_are_refused_where_dotty_rejects_them`).
40. **A view on the qualifier is searched with arguments typed for the member that does not
    apply** (dotty 3.9.0).
    - `FunProto.cacheTypedArg` keeps each argument typed against the first member's parameter
      type: `1` against `Long` is `1L`, an `if` of strings against `T <: AnyVal` is `StringOps`.
      `tryInsertImplicitOnQualifier` searches the view with these and finds none. The reference
      (Implicit Conversions, case 3) converts `e.m(args)` to `v(e).m(args)` when no member of
      `e` is applicable; dotty accepts `A.toB(A()).p(1, "s")` written out, and the call with
      the argument in a `val`. A sibling of entry 37.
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
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the VM and the JVM find the view, apply `B.p` and print `B.p 1 s` twice
      (case 3; `tests/jvm/viewargretyped`).
<!-- -->
45. **A JUnit test class nested in a class fails `-scalajs` with an internal error** (dotty
    3.9.0).
    - `JUnitBootstrappers.genNewInstance` calls `New(testClass.typeRef, Nil)`, but after
      `ExplicitOuter` the inner class's constructor takes the outer instance; `TypeAssigner`
      reports the arity mismatch of that `Apply` as the compile error.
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
    - **Checked**: 2026-12-18, reproduces; 2026-12-28 also with 3.10.1.
    - **scivolo**: no — `just js-build tests/js/refused/junitnested.scala` refuses the class: `the
      lowering does not support a JUnit test class nested in a class or trait` at 6:8.

46. **A default argument of a JS class in a local class crashes the backend** (dotty 3.9.0,
    Scala.js 1.22.0, `JSExportsGen.genCallDefaultGetter`).
    - The default getter lives in the companion of `In`, an object of the local class `Out`;
      the backend reaches it through exactly one capture of `In`'s JS constructor, which a JS
      class of a local class does not have, and asserts.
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
    - **Checked**: 2026-12-18, reproduces; 2026-12-28 also with 3.10.1.
    - **scivolo**: no — `scivolo-js` refuses it (`tests/js/refused/jsclasslocalinnerdefaults.scala`):
      `the Scala.js backend does not support a default argument of a nested class's constructor on
      Scala.js`.

47. **Two type pattern variables share the projection of their F-bound** (dotty 3.9.0,
    `Typer.typedAppliedTypeTree`'s `tparamBounds`).
    - `case x: Ord[t]` bounds `t <: Ord[Ord[?]#T]`; `Ord[?]#T` is one type for every scrutinee,
      so a value of one `Ord` class passes as the argument of another's.
    - The same projection makes dotty refuse the sound `tests/neg/i15272.scala` (`toE` bounded
      by `EdgeN[Cons[?, ?, ?]#NT]`, E057), which scala/scala3#15310 left as "still does not
      compile"; ours compiles it, and with a `@main` calling `inNodesTuple` on
      `Cons(1, Head("a", true))` prints `(1,a)` (JVM and VM).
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
    - **Checked**: 2026-12-18, reproduces; 2026-12-28 also with 3.10.1.
    - **scivolo**: no — it bounds each pattern-bound type by its own arguments, `t <: Ord[t]`,
      and refuses the program with `[E007] Found: u Required: t` at `y.self.self` (JVM and VM;
      #1085).

48. **A SAM lambda with an array and a by-name parameter crashes `ExpandSAMs`** (dotty 3.9.0,
    `ExpandSAMs.transformBlock`).
    - The wrapper that `needsArrayAdaptation` adds casts each argument whose type is not `=:=` the
      lambda's parameter type; a by-name parameter's reference is not `=:=` its `=> Int`, and the
      cast to `=> Int` asserts.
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
    - **Checked**: 2026-12-18, reproduces; 2026-12-28 also with 3.10.1, also with `--js`.
    - **scivolo**: no — ours casts only arguments of another parameter type; the JVM, the VM and
      Scala.js print `forced`, `forced`, `(1,7,7)`.

49. **`+=` on a `var` of a package object binds the package object to a value of a class that
    does not exist** (dotty 3.9.0, `Applications.typedApply`'s op-assignment, through
    `LiftComplex.liftAssigned`).
    - `pa.po.counter += 1` becomes `val $1$: pa.po.type = pa.po; $1$.counter = $1$.counter + 1`
      (`-Xprint:typer`); the backend erases `pa.po.type` to a class `pa/po`, and the module class
      is `pa/po/package$`.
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
    - **Checked**: 2026-12-28, reproduces with 3.9.0 and 3.10.0; 3.10.1 prints `1`.
    - **scivolo**: no — prints `1` on the JVM and the VM (`tests/jvm/packageobjectvars`).

50. **A refinement with conflicting bounds is accepted, which casts any type to any other**
    (dotty 3.9.0).
    - `x: N { type F >: String <: Int }` makes `String <: x.F <: Int`; `c(null)` passes the check.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 Conflict2.scala`

      ```scala
      trait N { type F }

      def c(x: N { type F >: String <: Int }): Int = (("s": x.F): Int)

      @main def Conflict2(): Unit = println(c(null))
      ```

    - **Expected**: a type error: the bounds of `F` conflict (`String` does not conform to `Int`).
    - **Observed**: compiles; `java.lang.ClassCastException: class java.lang.String cannot be cast
      to class java.lang.Integer` at `BoxesRunTime.unboxToInt`, from `Conflict2$package$.c`.
    - **Checked**: 2026-12-18, reproduces; 2026-12-28 also with 3.10.1.
    - **scivolo**: no — the JVM and the VM refuse it: `the typer does not support refinement with
      conflicting bounds` at 3:18; `type F >: Null <: T` for a type parameter `T` is accepted.
51. **`Class.getInterfaces` lists every trait of the linearization** (nativelib `Class.scala`,
    tools `Metadata.interfaces`; dotty `tests/run/redundantParents.scala`).
    - The JDK lists the interfaces a class names directly, without those its superclass or
      another of them implements; Scala Native returns its `interfaces` table, which holds every
      trait for `isAssignableFrom` (`checkHasTrait`), also those of superclasses, sorted by
      mangled name, so shorter names first (0.5.12: by type id).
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
      `List(interface T1, interface T2, interface Abc)`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: partly — the VM and an executable fill the table as Scala Native's code
      generator does and print the same, #1093; `scivolo-jvm`'s program prints the JDK's lists.

<!-- -->
51. **(51b) Aliases cyclic through type arguments crash the compiler** (dotty 3.9.0,
    `VarianceChecker.Validator.apply`, which follows `TypeAlias` without a cycle guard).
    - `checkNonCyclic` lets `D.T = Option[A.T]` through as an F-bounded cycle, because it is
      nested in an argument; the variance check then expands `A.T` without end.
    - Without `object Test` dotty reports "Recursion limit exceeded" at each alias (1:16, …).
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
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — `scivolo-jvm` and the VM report `Recursion limit exceeded. Maybe there is
      an illegal cyclic reference?` at each alias (1:16, 2:16, 3:16, 4:16) and at 6:8.
52. **A field of a JS class named by a `js.Symbol` fails at runtime** (Scala.js linker 1.22.0,
    `linker/shared/src/main/scala/org/scalajs/linker/analyzer/Infos.scala`,
    `InfoGenerator.genReferencedFieldClasses`: `case _: JSFieldDef => // Nothing to do.`).
    - dotty's IR is right: `val [mod:Names$.prop()]: int`, set as `this[mod:Names$.prop()] = 1`
      in the constructor. The analyzer does not traverse the name tree of a `JSFieldDef`, so it
      never reaches the getter `Names$.prop()`, which the emitter still calls in `defineProperty`.
      Methods named by a `js.Symbol` work.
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
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: yes — `scivolo-js`'s IR, linked without `-c`, fails in node with the same
      `TypeError`; `just js-link` (with `-c`) stops on IR checking errors (`Cannot find class
      scala.scalajs.js.Symbol`); #1090. `tests/js/jsnamesymbols` covers methods only.
53. **A type test of another instance's object inside that object tests `this`** (dotty 3.9.0,
    `tpd.ref`: a module whose class contains `ctx.owner` becomes `This` of that class, whatever
    its prefix).
    - Inside `object P` of `class Inner`, `x.isInstanceOf[o.P.type]` erases to `x eq this`
      instead of `x eq o.P()`.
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

    - **Expected**: `true false`.
    - **Observed**: `false true`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — ours tests `o.P()` (case 3; for `P.type` both test `this`); the JVM and
      the VM print `true false`.
54. **Which `CanEqual` given a search takes depends on unrelated code** (dotty 3.9.0,
    `Implicits.rank`: the first success of a coherent search, tried in the order
    `implicitMembers` gives, a hash order over name-table offsets; scala/scala3#27660).
    - For `CanEqual[Vector[Int], R]` both `canEqualSeqs` (`R = Vector[Nothing]`) and
      `canEqualSeq` (`R = Vector[Int]`) fit; an unrelated `val u = 1` flips dotty's choice.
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

    - **Expected**: the same result with and without `val u = 1`.
    - **Observed**: with `val u = 1` dotty prints `Vector[Nothing]`; without it, it reports
      `Ambiguous given instances: both given instance ints and given instance nothings match
      type Show[Vector[A]]`.
    - **Checked**: 2026-12-18, reproduces, the other way round than recorded before (which
      variant fails follows the hash order).
    - **scivolo**: no — ours takes the first in declaration order, `canEqualSeqs` (ADR 0151, case
      3); the JVM and the VM print `Vector[Nothing]` with and without `val u = 1`.
55. **A default argument of an export inherited from a library trait is not applied** (dotty
    3.9.0, Scala.js 1.22.0, `hasDefaultParams` of an exporter read from TASTy).
    - The JS method `pad` of a class mixing in the trait takes `n` as given; called without it,
      `undefined` is cast to `int`.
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
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: yes — `scivolo-js -d lo lib.scala`, `scivolo-js --cp lo -d bo bug.scala`,
      linked with `-c`, fail in node with the same error; #1091. `tests/js/jsexportslibrary`
      calls `pad` with both arguments.
56. **A JS class passing its parameter on to a JS parent's `val` fails at run time** (dotty
    3.9.0 `ParamForwarding`, Scala.js linker 1.22.0 and 1.23.0).
    - `class C(a: Int) extends P(a)` with `class P(val a: Int) extends js.Object`: dotty reads
      `a` as `super(constructorOf[P])::this["a"]`, a JS super property, which JS does not find
      on `P`'s prototype (the field is on the instance); the linker's `$resolveSuperRef` then
      calls `Object.getPrototyeOf` (sic), `TypeError: getPrototypeOf is not a function`. A local
      or inner parent fails earlier, as below.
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
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — `scivolo-js` keeps the parameter's field in JS classes and prints `15`
      (#541, case 3; `tests/js/users/paramforwarding`).
57. **A class of an object extending an inner JS class of its value fails at run time** (dotty
    3.9.0, Scala.js 1.22.0).
    - **Reproduce**: as 56, with `tests/js/refused/jsstaticextendsinner.scala` but its first line.
    - **Expected**: `8`.
    - **Observed**: `TypeError: Class extends value undefined is not a constructor or null`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — `scivolo-js` refuses it (#542): `the lowering does not support a static JS
      class extending an inner JS class on Scala.js` at 11:8; Scala.js IR has no static class with
      a nested JS superclass.
58. **A doubly nested F-bounded wildcard argument loops in `&` simplification** (dotty 3.9.0,
    `TypeComparer.distributeAnd`).
    - The denotation of `nn.N` asks for itself, without end also with `-Xss1g`: `argDenot`
      (`hiBound & rebase(...)`) -> `glb` -> `distributeAnd` -> `glbArgs` -> `singletonInterval`
      -> `isSingleton` -> `dealias` -> `nn.N.info`. `-source future` switches `distributeAnd`
      off (`enablesDistributeAnd`); dotty then types `node[Node[nn.N]](nn.child)` and prints
      `node`.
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
    - **Observed**: `Recursion limit exceeded` at 9:56, recurring `subtype nn.N <:< Node[?]`.
    - **Checked**: 2026-12-18, reproduces; with `-source future` it prints `node`.
    - **scivolo**: no — ours types that tree also without the option, and the JVM and the VM print
      `node` (case 3, #567; `nested_fbounded_wildcard_types_as_dotty_under_source_future`).
59. **A catch case binding a binding of `_` crashes the backends** (dotty 3.9.0
    `TryCatchPatterns`, Scala Native 0.5.13).
    - `isDefaultCase` takes `e @ (f @ _)` for a default case, so `TryCatchPatterns` leaves it a
      catch case. The backends bind only `e`, and the body's `f` is unknown: genBCode and
      Scala Native's genNIR fail with `NoSuchElementException: key not found: val f`. No
      scala/scala3 issue found.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`; also with `--native
      --native-version 0.5.13`.

      ```scala
      @main def bug(): Unit =
        try throw new IllegalStateException("ise")
        catch case e @ (f @ _) => println(f.getMessage)
      ```

    - **Expected**: `ise`.
    - **Observed**: the compiler crashes during `genBCode` (Native: `scalanative-genNIR`) with
      `java.util.NoSuchElementException: key not found: val f`.
    - **Checked**: 2026-12-18, reproduces on the JVM and Scala Native.
    - **scivolo**: no — our patmat moves the case into the fallback match, which binds both; the
      JVM, the VM, an executable and Scala.js print `ise` (case 3; `tests/jvm/catchnestedbinds`).
60. **An enum local to an inline method inlined in the same run lacks its synthetic members**
    (dotty 3.9.0, `compiler/src/dotty/tools/dotc/transform/PostTyper.scala`, the `BodyAnnot` of
    the method).
    - The body inlined from the same run is the `BodyAnnot` tree, which `SyntheticMembers` does
      not complete: the copied enum's values have no `ordinal` (`AbstractMethodError` at run
      time). Inlined from TASTy of an earlier run, the body has them and the program works.
    - A quote in such a method pickles the classes without them too: a macro splicing it is
      refused (`[E231] object creation impossible, since def ordinal: Int in trait Enum … is not
      defined`); the same quote in a non-inline method works.
    - Fix: give the kept body the synthetic members. No scala/scala3 issue found.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      inline def g: String =
        enum E { case A, B }
        E.values.mkString(",") + " " + E.B.ordinal

      @main def bug(): Unit = println(g)
      ```

      The quote, with `Macro_1.scala` and `Test_2.scala` below:
      `scala-cli compile --server=false --scala 3.9.0 -d m Macro_1.scala`, then
      `scala-cli compile --server=false --scala 3.9.0 --classpath m -d t Test_2.scala`.

      ```scala
      import scala.quoted.*

      object M:
        inline def inlined(using Quotes): Expr[String] = '{
          enum E { case A, B }
          E.values.mkString(",") + " " + E.B.ordinal
        }
        def impl(using Quotes): Expr[String] = inlined
        inline def run: String = ${ impl }
      ```

      ```scala
      @main def Test(): Unit = println(M.run)
      ```

    - **Expected**: `A,B 1` from both, as with `g` in a file compiled before or the quote in a
      non-inline method.
    - **Observed**: `bug` fails with `java.lang.AbstractMethodError: Method
      bug$package$$anon$1.ordinal()I is abstract`; `Test_2.scala` is refused with `[E231] object
      creation impossible, since def ordinal: Int in trait Enum in package scala.reflect is not
      defined`.
    - **Checked**: 2026-12-18, reproduces, both programs.
    - **scivolo**: no — inlined code keeps the members: `scivolo-jvm`'s programs print `A,B 1`,
      the VM prints `A,B 1` for `bug`; a quote pickles as dotty's
      (`tests/jvm/tastylib/inlinedquote`), and our macro expansion adds the members.
61. **A value class result of a structural member read through `reflectiveSelectable` is not
    boxed** (dotty 3.9.0 `Dynamic.handleStructural`, `maybeBoxingCast`; scala/scala3#19833).
    - Reflection returns the erased value (`Integer` for `Meters(v: Int)`), so `maybeBoxingCast`
      wraps it in the value class, but only if the qualifier before the conversion is a
      `reflect.Selectable`; through the implicit `reflectiveSelectable` it casts the unboxed value
      to the value class.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      import scala.reflect.Selectable.reflectiveSelectable

      class Meters(val v: Int) extends AnyVal
      class Road { def length: Meters = Meters(42) }

      def direct(r: AnyRef { def length: Meters }): Int = r.length.v
      @main def bug(): Unit = println(direct(Road()))
      ```

    - **Expected**: `42`, as with `class Road extends reflect.Selectable` and a qualifier of type
      `reflect.Selectable { def length: Meters }`.
    - **Observed**: `ClassCastException: class java.lang.Integer cannot be cast to class Meters`;
      also for a `val`, a method with `()` and a member of a type parameter's bound.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the JVM and the VM print `42`: through a conversion to `Selectable` the
      result is cast if it is a `V` already, as of a member `val v: A` of a `Box[A]` read as
      `{ val v: V }`, else boxed (`tests/jvm/structuralvalueclass`); refused where the underlying
      value may be a boxed `V` (`class V(val a: Any) extends AnyVal`), for which dotty's cast takes
      the underlying value for the result.
62. **An inner class through a structural member of singleton type crashes erasure** (dotty 3.9.0
    `Erasure.Typer.typedSelect`; related: scala/scala3#25204, the same assertion through an
    application).
    - `r.single` with `r: AnyRef { def single: o.type }` is a stable prefix (`tp.info.isStable`),
      so the typer accepts `new r.single.In` and `case _: r.single.In`; the outer instance or
      outer test then needs the value of `r.single`, a `TermRef` without a symbol, and erasure
      asserts.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      import scala.reflect.Selectable.reflectiveSelectable

      class Outer(val n: Int) { class In { def get = n } }
      val o = Outer(5)
      class Road { def single: o.type = o }

      def make(r: AnyRef { def single: o.type }): Int = (new r.single.In).get
      def test(r: AnyRef { def single: o.type }, x: Any): Boolean = x match
        case _: r.single.In => true
        case _ => false

      @main def bug(): Unit = println(make(Road()))
      ```

    - **Expected**: `5`, or an error that refuses the prefix.
    - **Observed**: `AssertionError: assertion failed: no owner from <none>/ <none> in r.single`
      during erasure.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the lowering refuses both (#712); the JVM and the VM: "the lowering does
      not support type tests of an inner class through this prefix" at 9:7.
63. **A structural method with a by-name parameter compiles and fails at runtime** (dotty 3.9.0
    `Dynamic.handleStructural`).
    - `hasStableErasure` accepts `=> Int` and the call passes the evaluated argument boxed, with
      `classOf[Function0]` for the erased parameter; `Method.invoke` gets an `Integer` for a
      `Function0` parameter.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      import scala.reflect.Selectable.reflectiveSelectable

      class Lazy { def get(x: => Int): Int = x * 2 }

      @main def bug(): Unit =
        val l: { def get(x: => Int): Int } = Lazy()
        println(l.get(21))
      ```

    - **Expected**: `42`, or a compile error as for a parameter of unstable erasure.
    - **Observed**: `java.lang.IllegalArgumentException: argument type mismatch` from
      `scala.reflect.Selectable.applyDynamic`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the JVM and the VM refuse the call (#715): `Structural access not allowed
      on method get because it has a parameter type with an unstable erasure` at 7:15.
64. **A structural call with an array parameter crashes the pickler** (dotty 3.9.0
    `TreePickler`, scala/scala3#27009, fixed in the next release).
    - The `classOf` of the erased parameter is a `JavaArrayType`, which `TreePickler` does not
      pickle; also for an opaque type over an array (`opaque type A = Array[Int]`).
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      import scala.reflect.Selectable.reflectiveSelectable

      class H { def f(x: Array[Int]): Int = x.length }

      @main def bug(): Unit =
        val h: { def f(x: Array[Int]): Int } = H()
        println(h.f(Array(1, 2)))
      ```

    - **Expected**: `2`.
    - **Observed**: `error when pickling tree classOf[Int[]]` and the compilation fails.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the JVM and the VM refuse the call (#715): `the typer does not support
      structural parameter of an array, value class or no class` at 7:13.
65. **A trait exporting from a value typed with `this` is cyclic when recompiled alone** (dotty
    3.9.0, scala/scala3#20245, open as a limitation).
    - `TyperOps` (self type `Context`) has `val unification = new Unification(using this)`
      without a type and `export unification.requireSubtype`. Compiled with `Context`, dotty
      accepts it. Recompiled against `Context`'s class file, the import of `effekt.source.resolve`
      (two extensions with `using Context`) asks for the base classes of `Context` -> those of
      `TyperOps` -> its signature -> the export -> the type of `unification` -> its right-hand
      side -> the base classes of `Context`.
    - **Reproduce**: dotty's `tests/neg/i20245` (six files), with `D=ref/dotty/tests/neg/i20245`:
      1. `scalac -d out1 D/Context_1.scala D/Messages_1.scala D/Tree_1.scala D/Typer_1.scala
         D/Unification_1.scala`
      2. `scalac -classpath out1 -d out2 D/Typer_2.scala`
      3. `scalac -d out3 D/Context_1.scala D/Messages_1.scala D/Tree_1.scala D/Typer_2.scala
         D/Unification_1.scala`
    - **Expected**: all three compile, as 1 and 3 do.
    - **Observed**: 2 fails with `[E046] Cyclic reference involving class Context` at 16:57 and
      at 10:7.
    - **Checked**: 2026-12-18, reproduces (with `scala-cli compile` for `scalac`).
    - **scivolo**: no — `scivolo-jvm` compiles all three (case 3, #738) once `Typer_2.scala`'s
      `//> using options -explain-cyclic` is dropped; with it, 2 and 3 are refused: `the typer does
      not support option -explain-cyclic`.
66. **A call in an inline argument of a transparent method sees the givens of the method's body**
    (dotty 3.9.0 `Inlining.InliningTreeMap`, `TreeMapWithImplicits`).
    - The typer expands the transparent call and leaves a non-transparent inline call of its
      inline argument inside the body's block. The Inlining phase enters the givens of every
      block, also of an expansion, into the implicit scope, so `summonFrom`, `summonInline` or a
      macro's `Expr.summon` in that call finds the body's local givens before those of the call
      site.
    - We are not sure that this is a bug. For it: the reference gives inline parameters "call
      semantics equivalent to by-name parameters", and the first program differs between the two;
      the second program is a valid call that dotty refuses. Against it: there is no upstream
      report or maintainer statement, and no program that dotty compiles and that fails at
      runtime. If upstream confirms the behaviour as intended, we follow dotty.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      import scala.compiletime.*

      trait TC[A] { def name: String }
      object TC:
        given TC[Long] with { def name = "global" }

      inline def sf: String = summonFrom { case t: TC[Long] => t.name }

      transparent inline def inlineParam(inline s: String): String =
        given TC[Long] with { def name = "body" }
        s
      transparent inline def byName(s: => String): String =
        given TC[Long] with { def name = "body" }
        s
      inline def plainInline(inline s: String): String =
        given TC[Long] with { def name = "body" }
        s

      @main def bug(): Unit =
        println(inlineParam(sf))
        println(byName(sf))
        println(plainInline(sf))
        locally:
          given TC[Long] with { def name = "site" }
          println(inlineParam(sf))
          println(byName(sf))
      ```

    - **Expected**: `global`, `global`, `global`, `site`, `site`.
    - **Observed**: `body`, `global`, `global`, `body`, `site`.
    - **Reproduce** (a valid call refused): the same command with

      ```scala
      import scala.compiletime.*

      trait TC[A] { def name: String }
      object TC:
        given TC[Long] with { def name = "global" }

      inline def si: String = summonInline[TC[Long]].name

      transparent inline def twoGivens(inline s: String): String =
        given a: TC[Long] with { def name = "a" }
        given b: TC[Long] with { def name = "b" }
        s

      @main def bug(): Unit =
        println(twoGivens(si))
      ```

    - **Expected**: `global`.
    - **Observed**: `[E172] Ambiguous given instances: both object b and object a match type
      TC[Long]` at the argument `si`, and the compilation fails.
    - **Checked**: 2026-12-18, reproduces, both programs; still not shown to be a bug (above).
    - **scivolo**: no — ours searches from the call site (case 3, #862;
      `tests/jvm/inlinearggivens`): the JVM and the VM print `global`, `global`, `global`, `site`,
      `site`, and `global` for the second program. Where a given the call saw is gone, as the
      parameter of a context function argument (`inline s: TC[Long] ?=> String`), ours takes
      `body` as dotty does (#1478).

<!-- -->
68. **A macro's selection of a top-level definition from its package fails at runtime** (dotty
    3.9.0 `QuotesImpl`, `Select.unique`).
    - `Select.unique(Ref(pkg), "topLevel")` finds the method in the package object and selects it
      from the package itself, also under `-Xcheck-macros`.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 M.scala U.scala`

      ```scala
      // M.scala
      package pt
      import scala.quoted.*

      def topLevel(n: Int): Int = n + 1

      object M:
        inline def three(): Int = ${ impl }
        def impl(using Quotes): Expr[Int] =
          import quotes.reflect.*
          val fun = Select.unique(Ref(Symbol.requiredPackage("pt")), "topLevel")
          fun.appliedTo(Literal(IntConstant(2))).asExprOf[Int]
      ```

      ```scala
      // U.scala
      @main def bug(): Unit = println(pt.M.three())
      ```

    - **Expected**: `3`.
    - **Observed**: `java.lang.NoClassDefFoundError: pt` at `U.scala:1`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — ours calls it on the package object (case 3, #844;
      `package_references_are_dotty_s` in `crates/jvm/tests/hello.rs`): `scivolo-jvm -d o M.scala
      U.scala`'s program prints `3`. The VM: not run, it takes one source file.

<!-- -->
67. **A block type that applies an alias to a local value's type member is unsound** (dotty 3.9.0
    `ApproximatingTypeMap.derivedAppliedType`, `TypeApplications.appliedTo`).
    - `Lam[x.H]` with `x` going out of scope becomes `Lam[?]`, which reduces to `Cell[List[?]]`,
      although `Cell[List[x.H]]` does not conform to it: `Cell` is invariant. With
      `def lam: Cell[List[H]]` dotty infers `Cell[? >: List[Nothing] <: List[Any]]` and reports
      the assignment below.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      class Cell[A](var a: A)
      object bug:
        type Lam[X] = Cell[List[X]]
        trait Holder { type H; def lam: Lam[H] }
        class Impl extends Holder { type H = Int; val lam = Cell(List(3)) }
        def main(args: Array[String]): Unit =
          val i = new Impl
          val a = { val x: Holder = i; x.lam }
          a.a = List("s")
          val n: Int = i.lam.a.head
          println(n)
      ```

    - **Expected**: a type error at `a.a = List("s")`.
    - **Observed**: compiles and throws `ClassCastException: class java.lang.String cannot be cast
      to class java.lang.Integer`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — ours infers the wildcard bounds for the alias too (case 3, #916;
      `tests/jvm/aliasavoid`), so it refuses `a` as an argument for `Cell[List[?]]` or a
      `Cell[List[T]]`, as dotty does without the alias; the JVM and the VM report `Found: ("s" :
      String)`, `Required: Nothing` at 9:15.

<!-- -->
69. **An override outside an object sees through the object's opaque type** (dotty 3.9.0
    `RefChecks.checkOverride`).
    - An opaque type is equal to its right-hand side only in the object that defines it. A member
      of a trait nested in that object, typed with the opaque type, is nevertheless implemented by
      one of the right-hand side outside. The same override is an E164 error when the opaque type
      is top-level or in a class instead of an object.
    - **Reproduce**: `scala-cli compile --server=false --scala 3.9.0 bug.scala`

      ```scala
      object O:
        opaque type I = Int
        trait T { def f: I }

      class C extends O.T { def f: Int = 1 }
      ```

    - **Expected**: `[E164]`, `f` has an incompatible type, as `val x: O.I = 1` outside `O` is an
      E007 error.
    - **Observed**: it compiles.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — ours reports an error in all three (case 3, #765); the JVM and the VM:
      `[E164]` at 5:26, `method f of type => Int has incompatible type`.
70. **Assignments to a variable with a `@targetName` are lost** (dotty 3.9.0 `PostTyper`,
    `Memoize`).
    - `PostTyper` drops the annotation from the setter, so after erasure the getter and field of
      `@targetName("b") var y` are named `b` and the setter `y_=`. `Memoize` looks for the setter's
      field as `y`, finds none and leaves its body empty. With two variables of a trait whose
      target names are swapped, the setter of one stores in the field of the other.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      import scala.annotation.targetName

      class A { @targetName("b") var y = 2 }
      trait T { @targetName("b") var y = 2 }
      class B extends T
      trait U { @targetName("b") var a = 1; @targetName("a") var b = 2 }
      class C extends U

      @main def bug(): Unit =
        val a = new A
        a.y = 3
        println(a.y)
        val b = new B
        b.y = 3
        println(b.y)
        val c = new C
        c.a = 3
        println((c.a, c.b))
      ```

    - **Expected**: `3`, `3`, `(3,2)`.
    - **Observed**: `2`, `2`, `(1,3)`.
    - **Checked**: 2026-12-18, reproduces (the crash below not rerun).
    - **scivolo**: no — ours finds the getter by its source name and gives the class the same
      members (case 3, #936; `tests/jvm/targetnamevars`): the JVM and the VM print `3`, `3`,
      `(3,2)`.
    - The same lookup crashes the compiler (`Failure to disambiguate overloaded reference`) on
      `import scala.annotation.targetName; class C { @targetName("b") var y = 1; var b = "s" }`;
      expected: it compiles, as with `val`s.
71. **A macro refuses an argument with a local case class of a primitive field** (dotty 3.9.0
    `Splicer.checkEscapedVariables`, `SyntheticMembers.caseHashCodeBody`).
    - `SyntheticMembers` puts its members before the class's own. The synthetic `hashCode` refers to
      a field by `Ident(x)`, and the check knows `x` only after its definition.
    - **Reproduce**: `scala-cli compile --server=false -S 3.9.0 M.scala U.scala`

      ```scala
      // M.scala
      package pt
      import scala.quoted.*
      object M:
        inline def id[T](inline body: T): T = ${ idImpl('body) }
        def idImpl[T: Type](body: Expr[T])(using Quotes): Expr[T] = body
      ```

      ```scala
      // U.scala
      object U:
        def main(args: Array[String]): Unit =
          println(pt.M.id { case class P(x: Int); P(1) == P(1) })
      ```

    - **Expected**: it compiles and prints `true`, as with `case class P(x: String)`, or with
      `override def hashCode = x` in the class.
    - **Observed**: `While expanding a macro, a reference to value x was used outside the scope
      where it was defined`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — ours takes members of a class in scope as in scope, and reports the other
      escaped references (case 3, #925;
      `local_case_classes_in_macro_arguments_keep_their_synthetic_members` in
      `crates/jvm/tests/same_run_macros.rs`): `scivolo-jvm -d o M.scala U.scala`'s program prints
      `true`. The VM: not run, it takes one source file.
72. **An annotation argument escapes the scope of what it refers to** (dotty 3.9.0
    `Typer.escapingRefs`, `MethodType.toFunctionType`).
    - `foreachPart` does not look into annotations, so a type that mentions a local value or a
      parameter only in an annotation argument is not avoided, and the inferred type outside keeps
      the reference.
    - **Reproduce**: `scala-cli compile --server=false -S 3.9.0 -d a A.scala`, then
      `scala-cli compile --server=false -S 3.9.0 --jar a B.scala`

      ```scala
      // A.scala
      class ann(n: Int) extends scala.annotation.StaticAnnotation
      object A {
        def id(x: Int): Int @ann(x) = x
        val b = { val z = 1; id(z) }
      }
      ```

      ```scala
      // B.scala
      object B { val c = A.b; def main(args: Array[String]): Unit = println(c) }
      ```

    - **Expected**: both compile, and `B` prints `1`.
    - **Observed**: `B.scala` crashes the compiler: `assertion failed: unresolved symbols: value z
      in object A`.
    - A parameter of a method type escapes the same way, and the compiler crashes on the file
      itself: `class ann(n: Int) extends scala.annotation.StaticAnnotation; object E { def m(a:
      Int, b: Int @ann(a)): Int = a + b; val f = m }`; expected: it compiles; observed: `assertion
      failed: orphan parameter reference: TermParamRef(a)`.
    - **Checked**: 2026-12-18, reproduces, both.
    - **scivolo**: no — ours gives the argument the type of the value, `@ann(_: Int)`, and leaves
      the annotation off in a function type and where a lambda's parameter or local value leaves
      the lambda (case 3, #933; `Escaping` in `tests/jvm/tastylib/mappedannotationlib/lib.scala`):
      `scivolo-jvm` compiles both, `B` prints `1`, and compiles `object E`.
73. **A pattern of the self alias matches every value** (dotty 3.9.0 `PatternMatcher`).
    - `patternPlan` gives a pattern that is a `This` tree the plan of a wildcard
      (`case WildcardPattern() | This(_) => onSuccess`), and the typer makes the self alias a `This`.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      class Box { self =>
        def same(x: Any): Boolean = x match
          case `self` => true
          case _ => false
      }

      @main def bug(): Unit = println(Box().same("s"))
      ```

    - **Expected**: `false`.
    - **Observed**: `true`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — ours compares with `==` (case 3; `tests/jvm/selfaliaspatterns`); the JVM
      and the VM print `false`.
    - dotty itself is compiled with the bug: in `nonDependentResultApprox` the case
      ``TermParamRef(`thisLambdaType`, _)`` matches the parameters of every method, so the result of
      `(x: T) => R { def m(y: T): (x.X, y.X) }` without `x` has `(T#X, T#X)`, not `(T#X, y.X)`. The
      type decides overloads, so ours does the same (`tests/jvm/innerdependentresults`).
74. **Two higher-kinded type members of a refinement are taken for the same type** (dotty 3.9.0
    `TypeComparer.isMatchingApply`).
    - `isMatchingApply` compares the symbols and prefixes of the type constructors. A type member
      only a refinement declares has no symbol, so `a.G[String]` conforms to `a.H[String]`.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 bug.scala`

      ```scala
      import scala.reflect.Selectable.reflectiveSelectable

      object bug {
        type R = { type G[+X]; type H[+X]; val g: G[String] }
        def other(a: R): a.H[String] = a.g
        class P { type G[+X] = List[X]; type H[+X] = Option[X]; val g: List[String] = List("p") }
        def main(args: Array[String]): Unit = {
          val p = new P
          val o: Option[String] = other(p)
          println(o.get)
        }
      }
      ```

    - **Expected**: a type error at `a.g`.
    - **Observed**: compiles and throws `ClassCastException: class
      scala.collection.immutable.$colon$colon cannot be cast to class scala.Option`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — ours compares the names too (case 3, #935;
      `variances_of_refinement_type_members`); the JVM and the VM report a type mismatch at 5:33.
75. **A member whose type has an annotation argument with a class cannot be used from its TASTy**
    (dotty 3.9.0; the method at fault is not traced).
    - dotty reports a cycle while it computes the member's signature.
    - **Reproduce**: `scala-cli compile --server=false -S 3.9.0 -d a A.scala`, then
      `scala-cli compile --server=false -S 3.9.0 --jar a B.scala`

      ```scala
      // A.scala
      class ann(n: Any) extends scala.annotation.StaticAnnotation
      object A {
        def id(k: Int): Int @ann(new Object { val x = k }) = k
        val a = id(3)
      }
      ```

      ```scala
      // B.scala
      object B { def main(args: Array[String]): Unit = println(A.a) }
      ```

    - **Expected**: both compile, and `B` prints `3`, as when dotty compiles both files in one run.
    - **Observed**: `[E046] Cyclic reference involving val a` at `B.scala:2:59`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — ours leaves the annotation off in a type inferred from the member's (case
      3, #933): `scivolo-jvm` compiles both, and `B` prints `3`.
76. **`stackalloc` drops a call whose argument is a size conversion** (Scala Native 0.5.13, Scala 3):
    fixed by scala-native/scala-native#5709, whose `stackalloc[Byte](size * 2.toUSize)` allocates
    `size * 2` bytes.
    - **Checked**: 2026-12-18, reproduces in 0.5.13: `just aot-native stackallocsizes 64M` prints
      `false` for `size * 2.toUSize` and four other sizes, then aborts with a
      `java.lang.NullPointerException`.
    - **scivolo**: no — `just aot-repeat stackallocsizes 1 64M`: `0 of 1 runs failed`.
77. **`stackalloc` reads an unsigned size as a signed one** (Scala Native 0.5.13, Scala 3,
    `NirGenExpr.getUnboxedSize`, which drops `ubyteToUSize` and `unsignedOf` and widens with `SSizeCast`).
    - A `UByte` of 200 becomes the size -56, also as `stackalloc[Byte](n.toUByte)`; a `UInt` of
      2^31 or more, also through `unsignedOf` or `castIntToRawSizeUnsigned`, a size near 2^64. It
      also drops `castRawSizeToInt`, so a size of 2^32 + 1024 is not truncated to 1024.
    - Fixed by scala-native/scala-native#5709 (not released): it widens every unsigned number with
      zeros and keeps `castRawSizeToInt` and `castIntToRawSizeUnsigned`.
    - **Reproduce**: `scala-cli run --server=false --native --native-version 0.5.13 -S 3.9.0 bug.scala`

      ```scala
      import scala.scalanative.unsafe._
      import scala.scalanative.unsigned._

      object bug {
        def main(args: Array[String]): Unit = {
          val n = (200 + args.length).toUByte
          val a = stackalloc[Byte](n).toLong
          val b = stackalloc[Byte](n).toLong
          println(a - b)
        }
      }
      ```

    - **Expected**: allocations at least 200 bytes apart: `a - b` of at least `200` where the stack
      grows downwards, at most `-200` where it grows upwards.
    - **Observed**: `0`, and the program does not end.
    - **Checked**: 2026-12-18, reproduces: `0`, then killed after 120 s.
    - **scivolo**: no — ours follows #5709, so every `UInt` size and every non-literal `Int` size
      of `stackalloc` gets `zsizecast` (case 3, #1013, #1033, `tests/aot/stackallocsizes`,
      `crates/lower/tests/stackalloc_sizes.rs`); an executable prints `-272` (its `stackalloc`
      memory grows upwards) and ends.
78. **A loop reuses `stackalloc` memory that a `var` still points to** (Scala Native 0.5.13
    `MergePostProcessor.TrackStackallocEscape`).
    - The test whether the memory escapes an iteration does not follow a pointer through the block
      that joins the branches of an `if`, so a conditional assignment does not count and the next
      iteration gets the same memory. A list works, `node._2 = head; head = node`.
    - The same happens to a pointer kept in an array, an object, a closure, a captured `var` or other
      `stackalloc` memory, and to one of the iteration before that is read after the loop: 29 lines
      of `tests/aot/stackallocs` differ.
    - Read from the source, not run: a pointer computed in a block after the allocating one is
      missed too, as `shortestPath` builds the cycle backwards and the `dropWhile`/`takeWhile` walk
      visits the allocating block and its predecessors.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 --native --native-version 0.5.13 bug.scala`

      ```scala
      import scala.scalanative.unsafe.*

      object Fresh {
        def main(args: Array[String]): Unit = {
          var first: Ptr[Int] = null
          var i = 1
          while (i <= 2) {
            val p = stackalloc[Int]()
            !p = i
            if (first == null) first = p
            i += 1
          }
          println(!first)
        }
      }
      ```

    - **Expected**: `1`: the memory is "available until the enclosing method returns"
      (`docs/user/interop.md`).
    - **Observed**: `2`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — executables give each iteration new memory (case 3, #175); an executable
      and the VM print `1`.
79. **The collector reclaims an array that only a `CStruct` or `CArray` points into** (Scala Native
    0.5.13 `FieldLayout.referenceOffsetsValue`).
    - The collector scans the raw pointer field of `unsafe.Ptr` only, not the same field of
      `CStruct0` to `CStruct22` and `CArray`.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 --native --native-version 0.5.13 bug.scala`

      ```scala
      import scala.scalanative.unsafe.*

      object keptstructs {
        type Node = CStruct2[Int, Ptr[Byte]]

        def make(i: Int): Node = {
          val node = new Array[Byte](1024).at(0).asInstanceOf[Ptr[Node]]
          node._1 = i
          !node
        }

        def main(args: Array[String]): Unit = {
          val nodes = new Array[Node](100)
          for (i <- 0 until 100) nodes(i) = make(i + 1)
          System.gc()
          for (_ <- 0 until 20000) java.util.Arrays.fill(new Array[Int](256), -7)
          println(nodes.map(_._1).sum)
        }
      }
      ```

    - **Expected**: `5050`.
    - **Observed**: `159506126` in one run on macOS arm64; the number depends on what took the memory.
    - **Checked**: 2026-12-18, reproduces (`147676008`).
    - **scivolo**: no — ours scans every raw pointer field (case 3, #175, `tests/aot/structkept`);
      an executable and the VM print `5050`.
80. **The first thread C created hangs when it calls Scala code** (Scala Native 0.5.13
    `externalThreads.c`, `Thread.adoptExternalThread`).
    - A thread that `pthread_create` started calls a `CFuncPtr`; before the program started a
      `Thread`, the call never reaches the Scala function, also after `Thread.currentThread()` on
      main. After a started and joined `Thread` it runs (`tests/aot/foreignexit` starts one). The
      cause is not known.
    - **Reproduce**: `tests/aot/foreignfirst/foreignfirst.scala` (below), `just aot-native foreignfirst 64M`
      (`scala-cli --power package --native --native-version 0.5.13`, run with a 20 s alarm); ours
      with `just aot-repeat foreignfirst 5 2M`

      ```scala
      import scala.scalanative.posix.pthread.{pthread_create, pthread_join}
      import scala.scalanative.posix.sys.types.pthread_t
      import scala.scalanative.unsafe.*

      object foreignfirst {
        val start: CFuncPtr1[CVoidPtr, CVoidPtr] = (_: CVoidPtr) => {
          println("in a thread C created")
          null
        }

        def main(args: Array[String]): Unit = {
          val id = stackalloc[pthread_t]()
          pthread_create(id, null, start, null)
          pthread_join(!id, null)
          println("joined")
        }
      }
      ```

    - **Expected**: `in a thread C created`, then `joined`.
    - **Observed**: nothing; the program runs until killed (20 s), with a heap of 2 MB or 64 MB.
    - **Checked**: 2026-12-18, reproduces (64 MB): nothing printed, killed after 20 s.
    - **scivolo**: no — executables run it (case 3, #596): `just aot-repeat foreignfirst 5 2M`,
      `0 of 5 runs failed`.
81. **A virtual thread that parks in an object's constructor crashes the program** (Scala Native
    0.5.13 `module_load.c`, `runtime/package.scala` `initializeModule`).
    - `module_load.c` keeps the construction in progress in a thread-local list of its OS thread.
      A virtual thread that parks in the constructor leaves its carrier: another virtual thread
      there takes the object under construction as its own, and the constructor ends on another
      carrier, whose list it pops.
    - **Reproduce**: `tests/aot/modulepark/modulepark.scala` (below), `just aot-native-repeat
      modulepark 5 8M` (`scala-cli --power package --native --native-version 0.5.13`); ours with
      `just aot-repeat modulepark 30 8M`

      ```scala
      import java.util.concurrent.atomic.AtomicInteger

      val constructions = new AtomicInteger

      object Slow:
        val value: Int =
          constructions.incrementAndGet()
          Thread.sleep(200)
          42

      val Readers = 16

      @main def modulepark(): Unit =
        val values = new Array[Int](Readers + 1)
        val first = Thread.ofVirtual().start(() => values(0) = Slow.value)
        Thread.sleep(50)
        val readers = Array.tabulate(Readers)(i => Thread.ofVirtual().start(() => values(i + 1) = Slow.value))
        first.join()
        readers.foreach(_.join())
        println(s"values ${values.distinct.mkString(" ")}")
        println(s"constructions ${constructions.get}")
      ```

    - **Expected**: `values 42`, `constructions 1`.
    - **Observed** (macOS arm64): 5 of 5 runs end by SIGSEGV (`Unhandled signal 11, si_addr=0x8`)
      without output.
    - **Checked**: 2026-12-18, reproduces: 5 of 5 runs failed, SIGSEGV.
    - **scivolo**: no — executables pin a virtual thread to its carrier while it constructs an
      object or waits for one, as the JVM does in class initialization (case 3, #1018): `just
      aot-repeat modulepark 30 8M`, `0 of 30 runs failed`.
    - Fixed by scala-native/scala-native#5417 (issue #5413), not released: it keeps the chain of
      constructions with the virtual thread, swapped at mount and unmount, and does not pin. Taken
      from GitHub's API in the review of #1043 (merged, after the release v0.5.13).
82. **A virtual thread that waits for an object's construction outside its continuation crashes
    the program** (Scala Native 0.5.13 `runtime/package.scala`
    `waitForModuleInitializationMultithreaded`, `VirtualThread.scala` `RunLoop`).
    - The carrier runs some code of a mounted virtual thread outside its boundary: before it
      (`Continuations.single.enter`), after its body (`Success` in `runBody`), after a resume
      (`Reference.reachabilityFence`) and the uncaught exception handler. A wait there for an object
      another thread constructs suspends with `Object.wait`: to the thread's boundary, which does
      not enclose the caller, or without one, which throws `IllegalMonitorStateException` from the
      wait's `synchronized`. The runtime's own objects make this a rare race at the start of a
      program with virtual threads.
    - **Reproduce**: `tests/aot/vmodulewait/vmodulewait.scala` (below), `just aot-native-repeat
      vmodulewait 5 64M`; ours with `just aot-repeat vmodulewait 10 4M`

      ```scala
      import java.util.concurrent.CountDownLatch
      import java.util.concurrent.atomic.AtomicReference

      object Started:
        val latch = new CountDownLatch(1)

      object Slow:
        val value: Int =
          Started.latch.countDown()
          Thread.sleep(300)
          42

      @main def vmodulewait(): Unit =
        Started.latch
        val (inBody, handled) = (new AtomicReference[String], new AtomicReference[String])
        Thread.setDefaultUncaughtExceptionHandler((_, e) => handled.set(s"${e.getMessage} ${Slow.value}"))
        val threads = Seq(
          Thread.ofVirtual().start { () =>
            Started.latch.await()
            inBody.set(s"body ${Slow.value}")
          },
          Thread.ofVirtual().start { () =>
            Started.latch.await()
            throw new RuntimeException("handler")
          }
        )
        println(s"main ${Slow.value}")
        threads.foreach(_.join())
        println(inBody.get)
        println(handled.get)
      ```

    - **Expected**: `main 42`, `body 42`, `handler 42`, as the JVM prints.
    - **Observed** (macOS arm64): 5 of 5 runs stop with `[ScalaNative Continuations | Error] the
      boundary does not enclose the caller`.
    - **Checked**: 2026-12-18, reproduces: 5 of 5 runs, the same error.
    - **scivolo**: no — executables pin the virtual thread while it waits (case 3, #1018), as in
      81: `just aot-repeat vmodulewait 10 4M`, `0 of 10 runs failed`.
    - Fixed by scala-native/scala-native#5416 (issue #5414), not released: it loads the
      continuations' objects on the carrier before the first mount, and makes `Object.wait`
      re-acquire the monitor before it rethrows. Taken from GitHub's API in the review of #1043
      (merged, after the release v0.5.13); whether it covers the uncaught exception handler of this
      program is not known.
83. **A pinned virtual thread's wait for an object's construction hangs or recurses** (Scala
    Native 0.5.13 `runtime/package.scala` `waitForModuleInitializationMultithreaded`).
    - Only a platform thread sets `setAwaitingModuleInitialization` (`package.scala:303-304`), so a
      load nested in a virtual thread's wait (`cls.synchronized`, `Object.wait`) does not spin in
      `module_load.c:111` but waits again: a contended monitor enter allocates a `WaiterNode`
      (`ObjectMonitor.scala:117`), whose companion object another thread may be constructing, and
      its wait enters that monitor again, until `StackOverflowError`. Only a platform thread gives
      back a park permit a nested wait took (`package.scala:351-357`): a pinned virtual thread,
      which waits by parking its carrier, can then sleep through the outer `notifyAll`. A virtual
      thread is pinned there under a native callback (read from the sources, not run: released
      Scala Native crashes by 81 first), and in our executables (81).
    - **Reproduce**: `tests/aot/vmodulerace/vmodulerace.scala` (below) with our executables before
      #1043 (`just aot-stress vmodulerace 200 4M 12` on `origin/1018-suites`); Scala Native with
      `just aot-native-repeat vmodulerace 600 4M`

      ```scala
      import java.util.concurrent.CountDownLatch

      object Started:
        val latch = new CountDownLatch(1)

      object Slow:
        val value: Int =
          Started.latch.countDown()
          Thread.sleep(100)
          42

      val Waiters = 256

      @main def vmodulerace(): Unit =
        Started.latch
        val values = new Array[Int](Waiters + 1)
        val first = Thread.ofVirtual().start(() => values(0) = Slow.value)
        Started.latch.await()
        val waiters = Array.tabulate(Waiters)(i => Thread.ofVirtual().start(() => values(i + 1) = Slow.value))
        first.join()
        waiters.foreach(_.join())
        println(s"values ${values.distinct.mkString(" ")}")
      ```

    - **Expected**: `values 42`, as the JVM and our executables print.
    - **Observed** (macOS arm64): ours before #1043, 8 of 2400 runs failed: 7 hung (stopped after
      20 s), 1 `StackOverflowError` through about 1000 frames of `enterMonitor` →
      `scalanative_awaitForInitialization` → `waitForModuleInitializationMultithreaded` →
      `enterMonitor`, then a hang. Scala Native: 597 of 600 runs crash by 81 (SIGSEGV) first, so
      the hang is not shown there.
    - **Checked**: 2026-12-18, Scala Native as before: `just aot-native-repeat vmodulerace 20 4M`,
      18 of 20 runs crash by 81 (SIGSEGV); our executables before #1043 not rerun.
    - **scivolo**: no — executables let a virtual thread spin with back-off for an object instead
      (case 3, #1043): `just aot-repeat vmodulerace 100 4M`, `0 of 100 runs failed`.
84. **`Thread.getStackTrace` of the current thread is empty** (javalib, `java/lang/Thread.scala:191`).
    - It returns an empty array for every thread, though `new Throwable().getStackTrace()` lists the
      current thread's frames. The JDK lists them, `getStackTrace` first, and allows an empty array
      only to a VM without stack information. `ThreadTest.currentThreadGetStackTrace` asserts the
      empty array.
    - **Reproduce**: `scala-cli run --server=false --scala 3.9.0 --native --native-version 0.5.13 bug.scala`

      ```scala
      object bug {
        def main(args: Array[String]): Unit = {
          val frames = Thread.currentThread().getStackTrace()
          println(frames.length > 1)
          println(frames.headOption.map(_.getMethodName))
        }
      }
      ```

    - **Expected**: `true`, then `Some(getStackTrace)`, as on the JVM.
    - **Observed**: `false`, then `None`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the VM and executables list the frames through the overlay (case 3, ADR
      0008): the VM, an executable and the JVM print `true`, `Some(getStackTrace)`.
85. **A structural call reaches a private method** (Scala Native 0.5.13 `Reach.scala:439-456`,
    `:510-523`).
    - The methods a structural call (`dynmethod`) may call are a class's `responds`, which holds
      every method the class defines or inherits, private ones too. The JVM's `getMethod`, which
      `reflectiveSelectable` calls, finds public methods only.
    - **Reproduce**: the program below as `tests/aot/dynprivate/dynprivate.scala`, `just aot-native
      dynprivate 64M` (`scala-cli --power package --native --native-version 0.5.13`); the JVM with
      `just jvm-run tests/aot/dynprivate/dynprivate.scala dynprivate`, our executables with
      `just aot-src tests/aot/dynprivate dynprivate`

      ```scala
      import scala.reflect.Selectable.reflectiveSelectable

      class Priv { private def secret: Int = 7; def open: Int = secret }

      @main def dynprivate(): Unit =
        val p: Any = new Priv
        try println(p.asInstanceOf[{ def secret: Int }].secret)
        catch case e: NoSuchMethodException => println(e.getClass.getName)
      ```

    - **Expected**: `java.lang.NoSuchMethodException`, as the JVM prints.
    - **Observed**: `7`.
    - **Checked**: 2026-12-18, reproduces (`scala-cli run --native` of the program).
    - **scivolo**: no — the VM and executables call public methods only (case 3, #1046); the VM, an
      executable and the JVM print `java.lang.NoSuchMethodException`.
86. **A structural call does not reach a trait's default method** (Scala Native 0.5.13
    `Reach.scala:510-523`).
    - The methods a structural call may call are a class's `responds`, without the trait default
      methods it inherits (`defaultResponds`, `Reach.scala:461-466`). A lambda's class defines
      only the abstract method it implements, so a structural call of any other method of its
      trait throws: a default of a SAM trait, and on an `Int => Int` lambda, whose class defines
      `apply$mcII$sp` only, `apply(Object)` and `andThen` of `Function1`. The JVM finds inherited
      default methods.
    - **Reproduce**: the program below as `tests/aot/dynlambda/dynlambda.scala`, `just aot-native
      dynlambda 64M`;
      the JVM with `just jvm-run tests/aot/dynlambda/dynlambda.scala dynlambda`, our executables
      with `just aot-src tests/aot/dynlambda dynlambda`

      ```scala
      import scala.reflect.Selectable.reflectiveSelectable

      trait F { def apply(x: Int): Int; def extra: String = "extra" }

      def run(label: String)(body: => Any): Unit =
        try println(s"$label: $body")
        catch case e: NoSuchMethodException => println(s"$label: ${e.getClass.getName}")

      @main def dynlambda(): Unit =
        val f: F = x => x + 1
        run("default")((f: Any).asInstanceOf[{ def extra: String }].extra)
        val g: Int => Int = x => x * 2
        run("apply")((g: Any).asInstanceOf[{ def apply(x: Any): Any }].apply(4))
        run("andThen")((g: Any).asInstanceOf[{ def andThen(h: Any => Any): Any }].andThen(x => x).toString.nonEmpty)
      ```

    - **Expected**: `default: extra`, `apply: 8`, `andThen: true`, as the JVM prints.
    - **Observed**: `default: java.lang.NoSuchMethodException`, `apply:
      java.lang.NoSuchMethodException`, `andThen: java.lang.NoSuchMethodException`.
    - **Checked**: 2026-12-18, reproduces (`scala-cli run --native` of the program).
    - **scivolo**: no — the VM and executables find inherited default methods (case 3, #1046); the
      VM, an executable and the JVM print `default: extra`, `apply: 8`, `andThen: true`.
87. **An `@exported` function is left out when an `@extern` binding of its C name is in the
    same source directory** (Scala Native 0.5.13 `AbstractCodeGen.scala:147-174`, `genDefns`).
    - `Reach.reachModule` reaches the exported functions of every reached object, also in an
      application, and the code generator names them by their C names. It writes the definitions of
      one source directory, also of other packages, into one LLVM file (`CodeGen.outputFileId`).
      `genDefns` writes the declarations of a file before its definitions and skips a definition
      whose name it wrote already, so the `@extern` declaration of that name stands for the
      definition, which is left out.
    - **Reproduce**: the program below as `Exported.scala`, `scala-cli --power package
      --server=false -S 3.9.0 --native --native-version 0.5.13 Exported.scala -o Exported`; ours
      with the file in a directory `dir`, `just aot-src dir Exported`

      ```scala
      import scala.scalanative.unsafe.*

      object Exported {
        @exported("scivolo_twice") def twice(x: CInt): CInt = x * 2

        @extern object c {
          @name("scivolo_twice") def again(x: CInt): CInt = extern
        }

        def main(args: Array[String]): Unit = println(c.again(21))
      }
      ```

    - **Expected**: `42`; without the binding, a C file calling `scivolo_twice` links with Scala
      Native.
    - **Observed**: the link fails with an undefined `_scivolo_twice` (macOS arm64).
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — executables define the exported function, which the binding calls (case
      3, #1029): an executable prints `42`.
88. **A class read from TASTy has `NoInits` whatever its parents' arguments** (dotty 3.9.0,
    `compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala:1119`, `readTemplate`).
    - `readParents(withArgs = false)` reads each parent as an `InferredTypeTree`, so
      `parentsKind` never sees a parent call with arguments and the flag comes from the body
      alone; `Namer` counts the arguments. A class whose parent arguments run code is then
      `isNoInitsRealClass` only against its TASTy, and the `InlineReducer` drops its
      construction from `new P(..).x`.
    - **Reproduce**: with `L.scala` and `Main.scala` below:

      ```scala
      package lib
      abstract class A0(n: Int)
      case class P(x: Int) extends A0({ println("P parent"); 1 })
      ```

      ```scala
      inline def get(inline p: lib.P): Int = p.x

      @main def Main(): Unit =
        println(get(lib.P(1)))
        println(get(new lib.P(2)))
        println("end")
      ```

      ```sh
      scala-cli run --server=false -S 3.9.0 L.scala Main.scala
      scala-cli compile --server=false -S 3.9.0 -d l L.scala
      scala-cli run --server=false -S 3.9.0 --classpath l Main.scala
      ```

      Ours: `scivolo-jvm -d l2 L.scala`, `scivolo-jvm --cp l2 -d out Main.scala`, `java -cp
      out:l2:ref/libs/scala-library-3.9.0.jar Main`.
    - **Expected**: `P parent`, `1`, `P parent`, `2`, `end` in both runs, as the joint run and
      ours print: compiling `L.scala` with `Main.scala` or reading it from TASTy does not change
      what `Main` does.
    - **Observed**: the run against the TASTy of `L.scala` prints `1`, `2`, `end`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — our typer counts the arguments in both cases, as joint compilation does;
      `Flags.show` gives dotty's flag from TASTy (case 3, #1059). `scivolo-jvm`'s separate run
      prints `P parent`, `1`, `P parent`, `2`, `end`. The VM: not run, it takes one source file.
89. **An array of a union of a value class with itself throws `ArrayStoreException`** (Scala
    3.9.0, `TypeErasure.scala`, `Erasure.scala`).
    - The class tag of `Lng | Lng` names `Lng`, so `Array.apply` makes an `Lng[]`, but the
      elements are erased to the underlying `long` and boxed as `java.lang.Long`, which the array
      does not take. dotty accepts the program and it fails at run time.
    - **Reproduce**: the program below as `vcarray.scala`, `scala-cli run --server=false -S 3.9.0
      vcarray.scala`; ours with `just jvm-run vcarray.scala vcarray`

      ```scala
      final case class Lng(v: Long) extends AnyVal

      object vcarray:
        def main(args: Array[String]): Unit =
          val a = Array[Lng | Lng](Lng(1))
          println(a.getClass.getSimpleName)
          println(a(0))
      ```

    - **Expected**: `Lng[]`, `Lng(1)`.
    - **Observed**: `java.lang.ArrayStoreException: java.lang.Long` in `ScalaRunTime.array_update`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — ours stores the boxed `Lng` (case 3, #1026): the JVM prints `Lng[]`,
      `Lng(1)`; the VM `ObjectArray` (Scala Native's array class), `Lng(1)`.
90. **A match type over a local value is approximated by its bound also where its values are
    taken** (dotty 3.9.0 `ApproximatingTypeMap.derivedMatchType` in `Types.scala`).
    - When a block's type is avoided, a match type whose scrutinee mentions a local value becomes
      the range `bound.bounds.lo .. bound.bounds.hi`, for a bound `B` the type `B`. A match type
      is only known to be below its bound, so at a contravariant position, as a function's
      parameter, dotty's `B` (here `List[Int] | String`) lets any `B` in.
    - **Reproduce**: `scala-cli run --server=false -S 3.9.0 bug.scala`

      ```scala
      trait T {
        type X
        def f: (X match { case Int => List[Int]; case _ => String }) => Unit
      }
      class I extends T { type X = Int; def f = (l: List[Int]) => println(l.head + 1) }

      object Test {
        def main(args: Array[String]): Unit = {
          val g = { val y: T = new I; y.f }
          g("s")
        }
      }
      ```

    - **Expected**: a type error at `g("s")`.
    - **Observed**: compiles and throws `java.lang.ClassCastException: class java.lang.String
      cannot be cast to class scala.collection.immutable.List`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — ours avoids it by the range `Nothing .. B`, so the parameter becomes
      `Nothing`; an inferred member type, and its generic signature, differ there (case 3, #1039,
      `tests/jvm/matchavoid`, `block_types_take_nothing_for_match_types_over_local_values`); the
      other approximating maps keep dotty's range. The JVM and the VM report `Found: ("s" :
      String)`, `Required: Nothing` at 10:6.
91. **A quote's local class with a member of a spliced type fails to type its own expansion**
    (dotty 3.9.0, `PickledQuotes.spliceTypes`).
    - The members of a local class in a quote keep the quote's spliced type symbol (`evidence$1$1`)
      in some types while others get the spliced type, so the expansion of a well-typed quote is
      refused with `E007` inside the class (`def get: V = x`). Whether it is refused depends on
      how the call site uses the class: `val o: Option[V] = Some(b.get)` expands. A well-typed
      quote yields well-typed code (the guarantee of quotes, Stucki et al., GPCE 2018); ours
      expands and runs it (case 3, #1075).
    - **Reproduce**: the two files below, `scala-cli run --server=false -S 3.9.0 Mac.scala
      Main.scala`; ours: `scivolo-jvm -d L Mac.scala`, `scivolo-jvm --cp L -d O Main.scala`,
      `java -cp O:L:ref/libs/scala-library-3.9.0.jar Main`.

      ```scala
      // Mac.scala
      import scala.quoted.*
      object Mac:
        inline def any[V](v: V): String = ${ anyImpl[V]('v) }
        def anyImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
          '{
            class Box(val x: V) { def get: V = x }
            new Box($v).get.toString
          }
      ```

      ```scala
      // Main.scala
      object Main:
        def main(args: Array[String]): Unit =
          println(Mac.any((1, "x")))
      ```

    - **Expected**: `(1,x)`, as ours prints.
    - **Observed**: `[E007] Type Mismatch Error` at `Mac.any((1, "x"))`: `Found: (Box.this.x :
      evidence$1$1)`, `Required: (Int, String)`, inlined from `def get: V = x`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — `scivolo-jvm` expands it and the JVM run prints `(1,x)`, with `Mac.scala`
      compiled by us and by dotty.
92. **An array of an intersection passed to a Scala 2 method has the wrong element class**
    (dotty 3.9.0, `TypeErasure` of a Scala 2 method's `Array[B with A]` vs the call's array).
    - The call creates the array with Scala 3's erasure of `B & A` (`A[]`) and passes it to the
      Scala 2 method, whose parameter erases as `B[]`: an accepted program fails at runtime.
    - **Reproduce**: `scala-cli --power compile -S 2.13.16 -d lib Base.scala`, then
      `scala-cli --power compile -S 3.9.0 -cp lib -d out Test.scala` and
      `java -cp out:lib:ref/libs/scala-library-3.9.0.jar Test`.

      ```scala
      // Base.scala
      package s2
      trait A
      trait B
      abstract class Base { def arrInter(xs: Array[B with A]): String }
      ```

      ```scala
      // Test.scala
      import s2.*
      class Sub extends Base { def arrInter(xs: Array[B & A]): String = "arrInter " + xs.length }
      object Test {
        def main(args: Array[String]): Unit = {
          val ab: B & A = new A with B {}
          val b: Base = new Sub
          println(b.arrInter(Array(ab)))
        }
      }
      ```

    - **Expected**: `arrInter 1`.
    - **Observed**: `java.lang.ClassCastException: class [Ls2.A; cannot be cast to class [Ls2.B;`
      at `Test$.main`.
    - **Checked**: 2026-12-18, reproduces.
    - **Not fixable at the call**: no element class fits both erasures (an `A[]` is no `B[]`). An
      array created as `B[]` at the call still fails once passed through a `val` or on to a Scala
      3 method, and a copy at the call loses the callee's writes (a wrong result instead of an
      exception).
    - **scivolo**: yes — `scivolo-jvm` compiles `Test.scala` the same way and the JVM run throws
      the same `ClassCastException`; copied from dotty on purpose (#1099,
      `an_array_of_an_intersection_into_a_scala2_method_fails_as_in_dotty`).

93. **An exception of `endCarrierCompensatedBlock` skips the `catch` and `finally` around the call**
    (tools): `Lower.genCallOp` emits the call of `Blocker.end` after a `@blocking` extern with
    `Next.None` instead of the unwind edge of the extern call, so the exception of a virtual thread
    scheduler leaves the function past its handlers.
    - **Reproduce**: `scala-cli --power package -S 3.9.0 --native --native-version 0.5.13 -o bug
      bug.scala`, then `./bug`.

      ```scala
      // bug.scala
      import java.util.concurrent.TimeUnit
      import scala.scalanative.runtime.{VirtualThread, VirtualThreadScheduler}
      import scala.scalanative.unsafe.*

      @extern object clib { @blocking def labs(n: CLong): CLong = extern }

      object scheduler extends VirtualThreadScheduler {
        @volatile var failing = false
        def execute(task: Runnable): Unit = new Thread(task).start()
        def schedule(task: Runnable, delay: Long, unit: TimeUnit): VirtualThreadScheduler.Cancellable = null
        override def beginCarrierCompensatedBlock(carrier: Thread): Boolean = failing
        override def endCarrierCompensatedBlock(carrier: Thread, attempted: Boolean): Unit =
          if (failing) { failing = false; throw new IllegalStateException("end") }
      }

      object bug {
        def call(): Unit =
          try { scheduler.failing = true; clib.labs(-3) }
          catch { case e: IllegalStateException => println("caught in call") }
          finally println("finally in call")

        def main(args: Array[String]): Unit = {
          VirtualThread.setDefaultScheduler(scheduler)
          Thread.ofVirtual().start { () =>
            try call() catch { case e: IllegalStateException => println("caught by the caller") }
          }.join()
        }
      }
      ```

    - **Expected**: `caught in call`, `finally in call`.
    - **Observed**: `caught by the caller`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the executable prints the expected lines.

94. **A method that nothing overrides runs on a null receiver** (tools): `Lower.genMethodOp` takes
    `genStaticMethod` for a method without a vtable slot before `genGuardNotNull`, so a method that
    does not read its receiver returns a result instead of throwing a `NullPointerException`.
    - **Reproduce**: `scala-cli --power package -S 3.9.0 --native --native-version 0.5.13 -o bug
      bug.scala`, then `./bug`; also with `--native-mode release-full`.

      ```scala
      // bug.scala
      class Box(val value: Int) { def constant: Int = 7 }

      object bug {
        def call(box: Box): Int = box.constant

        def main(args: Array[String]): Unit = {
          val none: Box = if (args.length > 5) new Box(1) else null
          println(try call(none) catch { case _: NullPointerException => "NullPointerException" })
        }
      }
      ```

    - **Expected**: `NullPointerException`.
    - **Observed**: `7`.
    - **Checked**: 2026-12-18, reproduces.
    - **scivolo**: no — the executable prints the expected line in every build mode.
95. **`synchronized` on `null` crashes instead of throwing** (Scala Native 0.5.13, `runtime.enterMonitor`):
    - `getMonitor` computes the address of the lock word of `null`, and `BasicMonitor.tryLock` reads it.
    - **Reproduce**: `scala-cli --power package -S 3.9.0 --native --native-version 0.5.13 -o bug
      bug.scala`, then `./bug`.

      ```scala
      // bug.scala
      object bug {
        def main(args: Array[String]): Unit = {
          val t = new Thread(() => ())
          t.start()
          t.join()
          try println((null: Object).synchronized(1))
          catch { case e: NullPointerException => println("npe") }
        }
      }
      ```

    - **Expected**: `npe`, as on the JVM.
    - **Observed**: `Unhandled signal 11` in `BasicMonitor.tryLock`; without the thread the program is built
      without multithreading, ignores the null and prints `1`.
    - **Checked**: 2026-12-19, reproduces.
    - **scivolo**: no — the overlay's `enterMonitor` checks for null (case 3, #1111, `tests/aot/syncnull`).
96. **`synchronized` evaluates its receiver three times** (Scala Native 0.5.13, `NirGenExpr.genSynchronized`):
    - The tree of the receiver is generated before the body, for `enterMonitor` and for `exitMonitor`. A body
      that assigns the variable holding the lock so releases another object, and the first stays locked.
    - **Reproduce**: `scala-cli --power package -S 3.9.0 --native --native-version 0.5.13 -o bug
      bug.scala`, then `./bug`.

      ```scala
      // bug.scala
      object bug {
        var lock: Object = new Object
        var calls = 0
        def next(): Object = { calls += 1; lock }

        def main(args: Array[String]): Unit = {
          val t = new Thread(() => ())
          t.start()
          t.join()
          val first = lock
          lock.synchronized { lock = new Object }
          println(Thread.holdsLock(first))
          next().synchronized(())
          println(calls)
        }
      }
      ```

    - **Expected**: `false`, `1`, as on the JVM.
    - **Observed**: `true`, `3`.
    - **Checked**: 2026-12-19, reproduces.
    - **scivolo**: no — the lowering evaluates it once (case 3, #1112, `tests/aot/synconce`).
97. **A `lazy val` in a super constructor argument of a nested class makes a class the JVM refuses**
    (`HoistSuperArgs`): `needsHoist` looks for methods and classes, not for lazy values, which
    `LazyVals` turns into methods only later. `LambdaLift` then makes the `$lzyINIT` method an
    instance method of the class, called on `this` before the super constructor. A top-level
    class works; a top-level `object` is refused with "super constructor cannot be passed a self
    reference".
    - **Reproduce**: `scala-cli run -S 3.9.0 bug.scala`.

      ```scala
      // bug.scala
      object bug {
        class Base(val n: Int)
        class C(a: Int) extends Base({ lazy val x = a + 1; x + x })
        def main(args: Array[String]): Unit = println(new C(1).n)
      }
      ```

    - **Expected**: `4`.
    - **Observed**: `java.lang.VerifyError: Bad type on operand stack` in `bug$C.<init>`.
    - **Checked**: 2026-12-19, reproduces.
    - **scivolo**: no — prints `4` on the VM, as an executable and on the JVM.
98. **A class in a secondary constructor that reads a trait parameter calls a getter that does not
    exist**: the class in the constructor calls `t()` on its enclosing class's enclosing class
    `Out` instead of on `In`.
    - **Reproduce**: `scala-cli run -S 3.9.0 bug.scala`.

      ```scala
      // bug.scala
      object bug {
        trait T(val t: Int)
        class Out {
          class In(i: Int) extends T(i) {
            def this(s: String) = { this(s.length); class K { def g = s.length + t }; println(new K().g) }
          }
        }
        def main(args: Array[String]): Unit = { val x = new Out; new x.In("ab") }
      }
      ```

    - **Expected**: `4`.
    - **Observed**: `java.lang.NoSuchMethodError: 'int bug$Out.t()'`.
    - **Checked**: 2026-12-19, reproduces.
    - **scivolo**: no — prints `4` on the VM and as an executable.
99. **A class runs the overridden method of a local trait** (Scala Native 0.5.13, tools): `K.m` is
    compiled to a call of `Q.m`, and the executable runs `P.m`.
    - **Reproduce**: `scala-cli --power package -S 3.9.0 --native --native-version 0.5.13 -o bug
      bug.scala`, then `./bug`.

      ```scala
      // bug.scala
      object bug {
        def superCall(a: Int): Int = {
          def f(i: Int): Int = i * 10 + a
          trait P { def m(b: Int): Int = { def g(y: Int): Int = f(y) + b; g(1) } }
          trait Q extends P { override def m(b: Int): Int = { def g(y: Int): Int = super.m(y) + a; g(b) } }
          class K extends Q
          new K().m(1)
        }

        def main(args: Array[String]): Unit = println(superCall(4))
      }
      ```

    - **Expected**: `19`, as on the JVM.
    - **Observed**: `15`.
    - **Checked**: 2026-12-20, reproduces.
    - **scivolo**: no — prints `19` on the VM, as an executable and on the JVM.
100. **An override of a local trait's method in a class in that trait does not override it**:
     `LambdaLift` gives `Q.m` the parameter `a` but not the override, so `r.m(2)` calls `Q.m` again.
     - **Reproduce**: `scala-cli run -S 3.9.0 bug.scala`.

       ```scala
       // bug.scala
       object bug {
         def mk(a: Int): Int = {
           trait Q { def m(b: Int): Int = { val r = new Q { override def m(c: Int) = c + a + b }; r.m(2) } }
           class K extends Q
           new K().m(1)
         }
         def main(args: Array[String]): Unit = println(mk(4))
       }
       ```

     - **Expected**: `7`.
     - **Observed**: `java.lang.StackOverflowError`.
     - **Also**: an anonymous class outside the trait does not override it either; a named class
       does. `scala-cli run -S 3.9.0 ov.scala`, also with `--native`, prints `K:L1 L1 L1 L1`;
       expected `K:L1 A:L1 B B`.

       ```scala
       // ov.scala
       object ov {
         def mk(c: Int): String = {
           trait L { def l: String = s"L$c" }
           class K extends L { override def l: String = "K:" + super.l }
           val a = new L { override def l: String = "A:" + super.l }
           val b = new L { override def l: String = "B" }
           s"${new K().l} ${a.l} ${b.l} ${(b: L).l}"
         }
         def main(args: Array[String]): Unit = println(mk(1))
       }
       ```

     - **Checked**: 2026-12-21, reproduces; `ov.scala` 2026-12-22, reproduces on the JVM and Scala
       Native.
     - **scivolo**: no — prints `7` (and `K:L1 A:L1 B B` for `ov.scala`) on the VM, as an
       executable and on the JVM: a method of a local trait that uses
       values and that a member of the unit overrides stays deferred, its body moved to a method taking them, which
       only `super` calls and the classes' forwarders call (case 3, #1144).
101. **A lazy value or object of a local trait that uses a value of the enclosing method is computed at each use**:
     `LambdaLift` gives `Q.u` the parameter `a`, not the class's accessor `K.u()`, which caches; `k.u` becomes
     `k.u(a)`, which calls the trait's method. Threads each compute it too. `override lazy val u` in
     a class does not override `Q.u` either.
     - **Reproduce**: `scala-cli run -S 3.9.0 bug.scala`, also with `--native`.

       ```scala
       // bug.scala
       object bug {
         def mk(a: Int): Int = {
           trait Q { lazy val u: Int = { println("computed"); a }; object O { def f = a } }
           class K extends Q
           val k = new K()
           println(k.O eq k.O)
           k.u + k.u
         }
         def main(args: Array[String]): Unit = println(mk(1))
       }
       ```

     - **Expected**: `true`, `computed` once, `2`, as with `abstract class Q`.
     - **Observed**: `false`, `computed` twice, `2`.
     - **Checked**: 2026-12-20, reproduces.
     - **scivolo**: no — the trait keeps `u()` as a deferred accessor and computes the value in a method of its own
       (case 3, #1137).
102. **A back-quoted pattern in a quote, or in an inline method of a library, matches every value**:
     TASTy does not hold the `Backquoted` attachment, so `PatternMatcher` takes the identifier read
     from TASTy for a variable pattern (`WildcardPattern`).
     - **Reproduce**: `scala-cli run -S 3.9.0 Mac.scala Main.scala`.

       ```scala
       // Mac.scala
       import scala.quoted.*
       object Mac {
         inline def m(x: Int): String = ${ mImpl('x) }
         def mImpl(x: Expr[Int])(using Quotes): Expr[String] =
           '{ val y = 3; $x match { case `y` => "y"; case _ => "other" } }
       }
       ```

       ```scala
       // Main.scala
       @main def run(): Unit = println(Mac.m(3) + " " + Mac.m(4))
       ```

     - **Expected**: `y other`; a back-quoted identifier is a stable identifier pattern (the
       language specification, 8.1.5).
     - **Observed**: `y y`.
     - **Reproduce**, inline method of a library: `scala-cli --power package --library -S 3.9.0
       Lib.scala -o lib.jar`, then `scala-cli run -S 3.9.0 --jar lib.jar Use.scala`.

       ```scala
       // Lib.scala
       object Lib {
         val own = 7
         inline def m(x: Int): String = x match { case `own` => "own"; case _ => "other" }
       }
       ```

       ```scala
       // Use.scala
       @main def use(): Unit = println(Lib.m(7) + " " + Lib.m(4))
       ```

     - **Expected**: `own other`, as `scala-cli run -S 3.9.0 Lib.scala Use.scala` prints.
     - **Observed**: `own own`.
     - **Checked**: 2026-12-20, both reproduce.
     - **scivolo**: no — prints `y other` and `own other` (case 3, `tests/jvm/inlinedidentifiers`).
103. **A recompiled macro expands in its old version where a macro of the class path has run it**: the class
     loader of the macros, with the old class, stays for the run of the suspended files
     (`Driver.finish` makes a new one from the second such run on).
     - **Reproduce**: `mkdir out`, then with `dotty.tools.dotc.Main -classpath out:LIBRARY -d out`: compile the three
       files, change both `2` in `M.scala` to `3`, compile `M.scala U.scala`, run `U`.

       ```scala
       // M.scala
       import scala.quoted.*
       object M { inline def v: Int = ${ impl }; def impl(using Quotes): Expr[Int] = Expr(2); def helper: Int = 2 }
       // H.scala
       import scala.quoted.*
       object H { inline def v: Int = ${ impl }; def impl(using Quotes): Expr[Int] = Expr(M.helper + 200) }
       // U.scala
       object U { def main(args: Array[String]): Unit = println((H.v, M.v)) }
       ```

     - **Expected**: `(203,3)`, as when `M.scala` is compiled before `U.scala`.
     - **Observed**: `(202,2)`.
     - **Checked**: 2026-12-20, reproduces.
     - **scivolo**: no — the new classes take the place of the old ones in the second run (case 3, #1151).
<!-- -->
107. **An argument for an inline parameter of an opaque type is refused**: the inlined body sees the argument as
     `Board` where the parameter was the `Long` of the opaque type's scope.
     - **Reproduce**: `scala-cli run -S 3.9.0 bug.scala`.

       ```scala
       // bug.scala
       object O {
         opaque type Board = Long
         object Board {
           val light: Board = 3L
           def make(n: Long): Board = n
           extension (a: Board) inline def &(inline o: Board): Board = a & o
         }
       }
       object Test {
         import O.*
         def main(args: Array[String]): Unit = println(Board.make(1L) & Board.light)
       }
       ```

     - **Expected**: `1`, as with `o: Board` without `inline`.
     - **Observed**: `[E007] Found: (O.Board.light : O.Board) Required: Long`.
     - **Checked**: 2026-12-20, reproduces.
     - **scivolo**: no — prints `1` (case 3).
<!-- -->
113. **A `@static` field read before its object is initialized is 0** (Scala Native 0.5.13): all static
     initializers run before `main`, one after the other, not at the first use; one that throws
     ends a program that does not use its object.
     - **Reproduce**: `scala-cli run --native --native-version 0.5.13 -S 3.9.0 --server=false bug.scala`.

       ```scala
       // bug.scala
       import scala.annotation.static

       class A
       object A:
         @static val x: Int = Z.y + 1

       class Z
       object Z:
         @static val y: Int = 41

       @main def test(): Unit = println(A.x)
       ```

     - **Expected**: `42`, as without `--native`.
     - **Observed**: `1`.
     - **Checked**: 2026-12-20, reproduces.
     - **scivolo**: yes — the VM and executables print `1` (#1217), `scivolo-jvm` prints `42`.
<!-- -->
119. **An inline accessor of a method whose type parameter is bounded by a type parameter of the
     receiver's class is refused**: `MakeInlineablePassing.abstractQualType` makes one `PolyType`
     of the inline method's types and the method's type parameters, and the typed forwarding call
     does not conform to its own bounds.
     - **Reproduce**: `scala-cli run -S 3.9.0 To.scala`.

       ```scala
       // To.scala
       package p:
         class Cell[A](val value: A):
           private[p] def to[B >: A](b: B): List[B] = List(value, b)
         object Cell:
           inline def to[A](c: Cell[A], a: A): List[Any] = c.to[Any](a)

       @main def run(): Unit = println(p.Cell.to(new p.Cell("c"), "d"))
       ```

     - **Expected**: `List(c, d)`, as without `inline`, and as with the same inline method inside
       `Cell` (`inline def to2(a: A): List[Any] = to[Any](a)`), whose accessor takes no receiver.
     - **Observed**: "Type argument B does not conform to lower bound A" at `to`, for code the
       compiler made.
     - **Evidence**: the inline method's body is well typed and the error is in the accessor,
       which dotty makes; no upstream report found (2026-12-20).
     - **Checked**: 2026-12-20, reproduces; both variants print `List(c, d)`.
     - **scivolo**: no — prints `List(c, d)` (case 3, `tests/jvm/boundedinlineaccessors`).
120. **A class defined in a quote keeps the spliced type's alias in its members**: the expansion
     of a macro whose quote defines a class with a member of a spliced type `T` is refused.
     `PickledQuotes.spliceTypes` maps the types of the quote's trees and symbols, but the member
     of the local class keeps the alias `evidence$1$1`.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Macros.scala Main.scala`.

       ```scala
       // Macros.scala
       import scala.quoted.*

       object M:
         inline def twice[T](inline x: T): List[T] = ${ twiceImpl[T]('x) }

         def twiceImpl[T: Type](x: Expr[T])(using Quotes): Expr[List[T]] =
           '{
             class Holder(val v: T) { def twice: List[T] = List(v, v) }
             new Holder($x).twice
           }
       ```

       ```scala
       // Main.scala
       @main def Main(): Unit = println(M.twice(5))
       ```

     - **Expected**: `List(5, 5)`.
     - **Observed**: "Found: (Holder.this.v : evidence$1$1) Required: Int" at `M.twice(5)`,
       for code the macro's quote made from a well-typed body.
     - **Evidence**: the quote is well typed for each `T`; no upstream report found (2026-12-20).
     - **Checked**: 2026-12-20, reproduces.
     - **scivolo**: no — prints `List(5, 5)` (case 3), as 0.3.3 does.
121. **A local trait method that uses a captured value clashes with its overload**: `LambdaLift` gives
     `B.z` the parameter `a`, so `z(a: Int)` and the overload `z(x: Int)` get one erased signature,
     and the trait's class file defines `z$(B, int)` twice.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 bug.scala`.

       ```scala
       // bug.scala
       object bug {
         def mk(a: Int, s: String): String = {
           trait B { def z: Int = a; def z(x: Int): Int = x * 2; def t: String = s + "!" }
           class K extends B
           val k = new K()
           s"${k.z} ${k.z(4)} ${k.t}"
         }
         def main(args: Array[String]): Unit = println(mk(4, "s"))
       }
       ```

     - **Expected**: `4 8 s!`, as with `abstract class B`.
     - **Observed**: `java.lang.ClassFormatError: Duplicate method name "z$" with signature
       "(Lbug$B$1;I)I" in class file bug$B$1`.
     - **Also**: an overload outside the trait, in a class, superclass, subtrait or other trait
       mixed in, overrides the lifted method without an error; `@targetName("zz") def z` beside
       `def zz(x: Int)` clashes as above.

       ```scala
       // bug2.scala
       object bug2 {
         def mk(a: Int): String = {
           trait B { def m: Int = a; def call: Int = m }
           class K extends B { def m(x: Int): Int = 1000 + x }
           val k = new K
           s"${k.m} ${k.call} ${k.m(1)}"
         }
         def main(args: Array[String]): Unit = println(mk(4))
       }
       ```

       Expected `4 4 1001`; dotty prints `1004 1004 1001`.
     - **Evidence**: dotty accepts the programs and writes a class file the JVM rejects or that
       prints wrong values; no upstream report found (2026-12-21).
     - **Checked**: 2026-12-21, both reproduce.
     - **Also**: a private method clashes the same way: with `private def z: Int = a` in `bug.scala`,
       dotty writes `z(int)` twice (`Duplicate method name "z" with signature "(I)I"`).
     - **scivolo**: no — prints `4 8 s!` and `4 4 1001` on the VM, as an executable and on the JVM:
       a local trait keeps each non-private method that uses local values, deferred, with its
       signature, and computes it in a method of fresh name `z$capturing$1(int)`; a private one
       taking local values gets a fresh name, `z$1(int)`, as `LambdaLift` names lifted local methods
       (case 3, #1144, #1273, #1276).

122. **A lambda for a trait whose super call needs a super accessor fails with
     `AbstractMethodError`**: `possibleSamMethods` leaves out super accessors, so
     `JavaPlatform.isSam`, whose comment says they "already show up as abstract methods", takes the
     trait for a functional interface; the `LambdaMetaFactory` class does not implement
     `F$$super$apply`, which only `ResolveSuper` adds to classes.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 bug.scala`.

       ```scala
       // bug.scala
       trait G { def apply(x: Int): Int = x }
       trait F extends G { override def apply(x: Int): Int = super.apply(x) + 1; def h(x: Int): Int }
       object bug {
         def main(args: Array[String]): Unit = {
           val f: F = x => x * 3
           println(f(1) + f.h(2))
         }
       }
       ```

     - **Expected**: `8`.
     - **Observed**: `java.lang.AbstractMethodError: Receiver class bug$$$Lambda/… does not define
       or inherit an implementation of the resolved method 'abstract int F$$super$apply(int)' of
       interface F.`
     - **Evidence**: dotty accepts the program and it fails at run time; the comment in
       `JavaPlatform.isSam` contradicts `possibleSamMethods`; no upstream report found (2026-12-22).
     - **Checked**: 2026-12-22, reproduces.
     - **Also**: Scala Native 0.5.13 (`scala-cli --power run --server=false --native
       --native-version 0.5.13 -S 3.9.0 bug.scala`) prints `7`, a wrong value without error. The
       same on both with `trait H extends F` declaring `h` instead of `F`, and on the JVM with `F`
       read from a library's TASTy.
     - **scivolo**: no — prints `8` on the VM, on the JVM and as an executable: a trait with a
       super accessor among its bases is no functional interface, its lambdas become anonymous
       classes (case 3, #1271).

<!-- -->
135. **A lambda for a local trait whose local parent has a super call crashes dotty in
     erasure**: `Erasure.adaptClosure` expects one method in `possibleSamMethods` of the lambda's
     type and finds two, the parent's outer accessor and the trait's abstract method.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 sublocal.scala`.

       ```scala
       // sublocal.scala
       object sublocal {
         def local(b: Int): Int = {
           trait LG { def apply(x: Int): Int = x }
           trait LF extends LG { override def apply(x: Int): Int = super.apply(x) + 1 }
           trait LH extends LF { def h(x: Int): Int }
           val f: LH = x => x * b
           f(1) + f.h(2)
         }
         def main(args: Array[String]): Unit = println(local(3))
       }
       ```

     - **Expected**: `8`.
     - **Observed**: `unhandled exception while running erasure`, `scala.MatchError:
       List(MethodType(List(), List(), …module class sublocal$)), MethodType(List(x), …))` at
       `Erasure$Boxing$.adaptClosure(Erasure.scala:456)`.
     - **Evidence**: a compiler crash on a program dotty's typer accepts; no upstream report found
       (2026-12-22).
     - **Checked**: 2026-12-22, reproduces on the JVM and with `--native --native-version 0.5.13`.
     - **scivolo**: no — prints `8` on the VM, on the JVM and as an executable (case 3, #1271).

<!-- -->
137. **A private member accessible at a selection from an intersection is joined with the other
     side's public member of another type**: inside `A`, `ab.m` of `ab: B & A` with
     `private def m: String` in `A` and `def m: Int` in `B` gets the joint member `m: String & Int`
     (`Denotation.meet`, `mergeSingleDenot` does not hide the accessible private member), which
     calls `A.m` and gives a `String` as an `Int`.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 privjoint.scala`.

       ```scala
       // privjoint.scala
       class A {
         private def m: String = "A.m"
         def test2(ab: B & A): Int = ab.m
       }
       trait B {
         def m: Int = 7
       }
       class C extends A with B

       object Test {
         def main(args: Array[String]): Unit = {
           val c = new C
           println(c.test2(c) + 1)
         }
       }
       ```

     - **Expected**: a type error, or `8` (the public member `B.m`, the only `m` of `C`).
     - **Observed**: `java.lang.ClassCastException: class java.lang.String cannot be cast to class
       java.lang.Integer` at `BoxesRunTime.unboxToInt`, from `A.test2`.
     - **Evidence**: an unsound program dotty accepts (a `String` typed `Int`); no upstream report
       found (2026-12-22).
     - **Checked**: 2026-12-22, reproduces on the JVM and with `--native --native-version 0.5.13`
       (`ClassCastException` from `A.test2`).
     - **scivolo**: no — refused on the VM and the JVM (`intersection member of an intersected
       type`), !1983.

<!-- -->
146. **`@unroll` on a parameter of a private method fails after the typer**: dotty's typer and
     `PostTyper.isValidUnrolledMethod` accept it (a private method is effectively final), then
     `UnrollDefinitions` makes a forwarder that calls the private default getter, which a later
     access check refuses with an error without a position.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 -O -experimental unrollprivate.scala`.

       ```scala
       // unrollprivate.scala
       import scala.annotation.unroll
       object P {
         private def p(x: Int, @unroll y: Int = 2): Int = x + y
         def main(args: Array[String]): Unit = println(p(1))
       }
       ```

     - **Expected**: `3`.
     - **Observed**: `method p$default$2 cannot be accessed as a member of (P : P.type) from
       package <empty>. private method p$default$2 can only be accessed from object P.`, no
       position, `1 error found`.
     - **Evidence**: an error on a program the spec of `@unroll` (SIP-61) and dotty's typer accept;
       no upstream report found (2026-12-23).
     - **Checked**: 2026-12-23, reproduces on the JVM.
     - **scivolo**: no — prints `3` on the VM and the JVM; a private method of a class that is
       not final is refused (`@unroll on a parameter of a private or inline method`), #765.

<!-- -->
150. **A quoted local class whose members mention a spliced type keeps them unspliced**: 3.9's
     `PickledQuotes.spliceTypes` maps a class only in its parents (`ReplaceSplicedTyped`), so a
     local class whose block mentions the spliced type `V` only in its members is not copied: its
     methods erase by `V`'s hole type (`Object`) while their bodies use the spliced type.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Mac.scala Use.scala`.

       ```scala
       // Mac.scala
       import scala.quoted.*
       object M:
         inline def param[V](v: V): String = ${ paramImpl[V]('v) }
         def paramImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
           '{
             class B { def f(a: V): String = { val b: V = a; List[V](b, a).toString } }
             new B().f($v)
           }
       ```

       ```scala
       // Use.scala
       object Use:
         def main(args: Array[String]): Unit =
           println(M.param(2))
       ```

     - **Expected**: `List(2, 2)`.
     - **Observed**: `java.lang.VerifyError: Bad local variable type` in
       `Use$B$1.f(Ljava/lang/Object;)Ljava/lang/String;` (`iload_1` of an `Object` slot).
     - **Evidence**: upstream report scala/scala3#25245, fixed by scala/scala3#26307 (3.10.0): such
       a class is copied, its members spliced, and members that then clash are refused with E120.
     - **Checked**: 2026-12-23, reproduces with 3.9.0; 3.10.1 prints `List(2, 2)`.
     - **scivolo**: no — prints `List(2, 2)` on the VM and the JVM, as 3.10.1 (case 3, #1076).

<!-- -->
152. **A type variable of a pattern bound by both halves of an intersection of a contravariant
     class is `Any`, which makes the selected case ill-typed**: matching `Sink[Int] & Sink[String]`
     (`trait Sink[-A]`) against `Sink[a]` in an inline match, each half gives `a` an upper bound,
     and `necessaryEither` (`TypeComparer.scala`) keeps neither, so `a` is `Any`. The case's body,
     well typed at its definition, is then refused in dotty's own expansion, although the case is
     selected and `a = Int | String` solves the pattern.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Contra.scala`.

       ```scala
       // Contra.scala
       import scala.compiletime.summonInline

       trait Sink[-A] { def put(a: A): String }

       inline def feed[T](s: T): String = inline s match
         case s: Sink[a] => s.put(summonInline[Int <:< a](1))

       @main def contra(): Unit =
         val s: Sink[Int] & Sink[String] = new Sink[Int | String] {
           def put(a: Int | String): String = a match
             case i: Int    => "int " + (i + 1)
             case s: String => "string " + s.length
         }
         println(feed(s))
       ```

     - **Expected**: `int 2`.
     - **Observed**: `[E007] Type Mismatch Error` at 14:14, `Found: Any, Required: Int | String`,
       in the code inlined from `Contra.scala:6`.
     - **Evidence**: a contradiction with dotty's own type check: the selected case's body is well
       typed for the pattern's solution `a = Int | String` and ill-typed for dotty's `a = Any`. No
       program found that dotty accepts and that fails at runtime. No upstream report found
       (GitHub search, 2026-12-23); related: scala/scala3#26969, where `necessaryEither` drops the
       incomparable bounds of an intersection of a contravariant class and infers `Nothing`, fixed
       by scala/scala3#27308 for 3.10.2 (not tried on this program).
     - **Checked**: 2026-12-23, reproduces.
     - **scivolo**: no — `a` is `Int | String`; the VM (`scivolo Contra.scala`) and the JVM
       (`scivolo-jvm`, then `java`) print `int 2` (case 3, `tests/jvm/contrabinders`, #1209). An
       inline match on `name[a]` gives `Int | String` where dotty gives `Any`.

<!-- -->
154. **Two classes of one binary name make dotty loop in MoveStatics**: after `Flatten`, a member
     class `X` of `P` and a top-level `class P$X` are two classes named `P$X` in one package;
     `MoveStatics.transformStats` groups them as a class and its companion, and `move`, finding
     neither an object, swaps its arguments forever.
     - **Reproduce**: `timeout 300 scala-cli run --server=false -S 3.9.0 clash2.scala`.

       ```scala
       // clash2.scala
       package a
       class P$X { def v = "top P$X" }
       object P { class X { def v = "P.X" } }
       @main def clash2(): Unit =
         println(new P$X().v)
         println(new P.X().v)
       ```

     - **Expected**: an error, `a.P$X and a.P$X produce classes that overwrite one another`
       (`PostProcessor.warnCaseInsensitiveOverwrite`, which the loop never reaches).
     - **Observed**: the warning that `P$X` should not contain `$`, then no end: killed by the
       timeout after 300 s; `jstack` shows `main` in `MoveStatics.move$1(MoveStatics.scala:66)`.
       The same with `class P { class X }` in place of the object, and with `object P { class Q {
       class X… } }` beside `object P$Q { class X… }` for a name `X…` of 241 characters, which
       `compactify` hashes (`scala-cli compile`, killed by `timeout 400`).
     - **Evidence**: a program dotty neither compiles nor refuses; no upstream report checked.
     - **Checked**: 2026-12-23, reproduces on the JVM.
     - **scivolo**: no — refused with the expected error on the VM and the JVM, by the typer that
       scivolo-aot shares (case 3, #1319).

155. **A `BoxedUnit` type pattern on a `Unit` value is called unreachable, and is taken**: the
     exhaustivity check finds `Unit` and `scala.runtime.BoxedUnit` disjoint and warns E030, but the
     test runs on the boxed `Unit` value, which is a `BoxedUnit`.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 UWarn.scala`.

       ```scala
       // UWarn.scala
       object UWarn:
         def isInt(x: Unit): Boolean = x.isInstanceOf[Int]
         def boxed(x: Unit): String = x match
           case v: scala.runtime.BoxedUnit => "boxed"
           case _ => "other"
         def main(args: Array[String]): Unit = println(s"${isInt(())} ${boxed(())}")
       ```

     - **Expected**: no E030 at 4:9, since the case is taken (the warning at 2:32 is right).
     - **Observed**: `[E030] Match case Unreachable Warning` at 4:9, then the run prints
       `false boxed`.
     - **Evidence**: the warning contradicts the run; no upstream report searched.
     - **Checked**: 2026-12-23, reproduces on the JVM.
     - **scivolo**: no — no E030 at 4:9, the warning at 2:32 as dotty, `false boxed` (#867).

<!-- -->
169. **An inlined local class lacks the super accessor its nested class calls**: `C.super.f` in a
     class nested in `C` calls `C.super$f`, which `SuperAccessors` declares in `C` before the
     inlining; in the copy of `C` an expansion makes, the accessor gets no body. The same with
     `super.f` in a local trait of an inline method, and with `C` in a macro's quote, an
     `AbstractMethodError`.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 OuterSuper.scala`.

       ```scala
       // OuterSuper.scala
       class Base { def f(x: Int): String = "Base" }

       object Lib:
         inline def nested: String =
           class C extends Base {
             class In { def g: String = C.super.f(2) }
             override def f(x: Int): String = "C"
           }
           val c = new C
           new c.In().g

       object OuterSuper:
         def main(args: Array[String]): Unit = println(Lib.nested)
       ```

     - **Expected**: `Base`, as without `inline`.
     - **Observed**: `java.lang.NoSuchMethodError: 'java.lang.String OuterSuper$C$1.super$f(int)'`.
     - **Evidence**: a program dotty accepts that fails at runtime; no upstream report found
       (GitHub search, 2026-12-27).
     - **Checked**: 2026-12-27, reproduces with 3.9.0 and 3.10.1.
     - **scivolo**: no — prints `Base` on the VM and the JVM (case 3, #1352).

<!-- -->
171. **`Symbol.spliceOwner.pos` has an offset of the macro's file in the calling file**: `Splicer`
     makes the splice's owner with `coord = tree.span`, the span of the splice in the file of the
     inline method, but `Symbol.source` finds the file of the owner, the calling file.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 SplicePos.scala UseSplicePos.scala`.

       ```scala
       // SplicePos.scala
       import scala.quoted.*
       object SplicePos {
         def impl(using q: Quotes): Expr[String] =
           val p = q.reflect.Symbol.spliceOwner.pos.get
           Expr(s"${p.sourceFile.name}: offset ${p.start} of ${p.sourceFile.content.get.length}")
         inline def at: String = ${ impl }
       }
       ```

       ```scala
       // UseSplicePos.scala
       object UseSplicePos {
         def main(args: Array[String]): Unit = println(SplicePos.at)
       }
       ```

     - **Expected**: a position in `UseSplicePos.scala`, or the one of the splice in
       `SplicePos.scala`.
     - **Observed**: `UseSplicePos.scala: offset 273 of 108`: the splice's offset in
       `SplicePos.scala`, past the end of the file named.
     - **Evidence**: the position contradicts itself; no upstream report searched.
     - **Checked**: 2026-12-27, reproduces on the JVM.
     - **scivolo**: no — `UseSplicePos.scala: offset 50 of 108`, the name of `main`, which owns
       the splice (case 3, #1336). A warning there is reported at the call, as dotty's.

<!-- -->
173. **An export of a Scala 2 macro crashes the compiler**: PostTyper throws a
     `ClassCastException` on the forwarder.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 ExportNat.scala`.

       ```scala
       // ExportNat.scala
       //> using dep com.chuusai:shapeless_2.13:2.3.13
       object ExportNat {
         export shapeless.Nat.apply
         def main(args: Array[String]): Unit = println("compiled")
       }
       ```

     - **Expected**: the error of a call, `Scala 2 macro cannot be used in Dotty`, or no forwarder.
     - **Observed**: `unhandled exception while running posttyper`, `Types$NoType$ cannot be cast to
       class dotty.tools.dotc.core.Types$MethodType` at `PostTyper.scala:579`.
     - **Evidence**: a crash; no upstream report searched.
     - **Checked**: 2026-12-27, reproduces on the JVM.
     - **scivolo**: no — refused by name, `export of a macro` (#1314).

174. **A Scala 2 method whose signature intersects its own type parameter is called with a
     descriptor its class file lacks**: `Scala2Erasure.pseudoSymbol` replaces a method's type
     parameter, a `TypeParamRef` in its signature, by its bound; in Scala 2 it is an abstract type,
     which no class shadows. A type parameter of a class, a `TypeRef`, is right.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 FieldApply.scala`.

       ```scala
       // FieldApply.scala
       //> using dep com.chuusai:shapeless_2.13:2.3.13
       object FieldApply {
         def main(args: Array[String]): Unit = println(shapeless.labelled.field[Int]("a"): String)
       }
       ```

     - **Expected**: `a`; `apply[V](v: V): V with KeyTag[K, V]` is `(Object)Object` in the class
       file.
     - **Observed**: `java.lang.NoSuchMethodError: 'shapeless.labelled$KeyTag
       shapeless.labelled$FieldBuilder.apply(java.lang.Object)'`.
     - **Evidence**: a program dotty accepts that fails at runtime; no upstream report searched.
     - **Checked**: 2026-12-27, reproduces on the JVM.
     - **scivolo**: no — prints `a`; test `scala2_class_files_are_read`,
       `tests/jvm/scala2/intersections` (#1314).

<!-- -->
181. **Overloads on classes of a quote are undefined at the macro's call**: a pickled call names
     the method by its signature, in which a class of the quote has the name of the place of the
     quote (`M$._$Item`); at the macro's call the class is `Use$._$Item`, so no signature
     matches. dotty then selects by name alone, which fails for an overloaded method.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 .` in a directory of both files.

       ```scala
       // Mac.scala
       import scala.quoted.*

       object M:
         inline def p: String = ${ pI }
         def pI(using Quotes): Expr[String] = '{
           class Item
           class Other
           class Box { def add(i: Item): String = "item"; def add(i: Other): String = "other" }
           new Box().add(new Item) + new Box().add(new Other)
         }
       ```

       ```scala
       // Use.scala
       object Use { def main(args: Array[String]): Unit = println(M.p) }
       ```

     - **Expected**: `itemother`, as without the macro.
     - **Observed**: `undefined: new Box().add # -1: TermRef(TypeRef(NoPrefix,class Box),add) at
       inlining` for both calls.
     - **Evidence**: a program refused for valid code of a quote; no upstream report searched.
     - **Checked**: 2026-12-27, reproduces with 3.9.0 and 3.10.1.
     - **scivolo**: no — prints `itemother` (case 3, #1365).

182. **An array spread into an inline method in the scope of an opaque type fails at run time**:
     `mapOpaquesInValueArg` casts the argument `arr*` to an intersection with the proxy of the
     object, so `paramBindingDef`, which looks for a `Typed` tree of a repeated type, does not wrap
     the array.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 .` in a directory of both files.

       ```scala
       // Mac.scala
       object M:
         opaque type O = Int
         def arr: Array[O] = Array(1, 2)
         inline def sum(xs: O*): Int = xs.sum
       ```

       ```scala
       // Use.scala
       object Use { def main(args: Array[String]): Unit = println(M.sum(M.arr*)) }
       ```

     - **Expected**: `3`, as without `inline`.
     - **Observed**: `java.lang.ClassCastException: class [I cannot be cast to class
       scala.collection.immutable.Seq` in `Use$.main`.
     - **Evidence**: a program dotty accepts that fails at run time; no upstream report searched.
     - **Checked**: 2026-12-27, reproduces with 3.9.0 and 3.10.1.
     - **scivolo**: no — prints `3` on the VM and the JVM (case 3, #1367).

183. **Imported givens shadow each other by their original names, not by the names the imports give
     them**: `import P1.x as a; import P2.x as b` leaves only `P2.x`, while `a` and `b` stay two
     givens if their original names differ.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Renamed.scala`.

       ```scala
       // Renamed.scala
       case class K(s: String)
       object P1 { given x: K = K("p1") }
       object P2 { given x: K = K("p2") }
       @main def Test(): Unit = {
         import P1.x as a
         import P2.x as b
         println(summon[K].s)
       }
       ```

     - **Expected**: E172, ambiguous given instances: no name visible at the search hides another.
     - **Observed**: prints `p2`.
     - **Evidence**: the comment on `ContextualImplicits` says that a renaming import `a => b` gives
       the reference the name `b`, and `RenamedImplicitRef.implicitName` is `alias`; but
       `combineEligibles` asks `cand.ref.implicitName`, and `ref` is the `underlyingRef`, which
       has the original name. No upstream report found (2026-12-27).
     - **Checked**: 2026-12-27, reproduces on the JVM.
     - **scivolo**: yes, copied: prints `p2` on the VM and the JVM (#1370).

184. **An array whose element type a case knows, passed as `a*` to Java varargs, fails with a
     `ClassCastException`**.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 ArrayInCase.scala`.

       ```scala
       // ArrayInCase.scala
       enum Ty[T] { case TString extends Ty[String] }
       def join[T](t: Ty[T], a: Array[T]): String = t match { case Ty.TString => String.join(",", a*) }
       @main def Test() = println(join(Ty.TString, Array("a", "b")))
       ```

     - **Expected**: prints `a,b`, as with `a: Array[String]`.
     - **Observed**: `ClassCastException`: `[Ljava.lang.String;` cannot be cast to
       `scala.collection.immutable.Seq`.
     - **Evidence**: the typer casts the argument, `a*.$asInstanceOf$[CharSequence*]`;
       `ElimRepeated.adaptToArray` asks whether the type of the cast, a repeated type, is an array,
       and passes the array to `seqToArray`. No upstream report found (2026-12-27).
     - **Checked**: 2026-12-27, reproduces on the JVM.
     - **scivolo**: no: prints `a,b` on the VM and the JVM.

<!-- -->
187. **The cases of a refined sealed type are called unreachable, and are taken**: a child of the
     sealed trait without the refined member does not fit the refinement (`refineUsingParent`), so
     the type decomposes into no parts, though a subclass of the child has the member.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 RefinedSealed.scala`.

       ```scala
       // RefinedSealed.scala
       sealed trait T1
       case class CB(x: Int) extends T1
       class D extends CB(1) { def y = 1 }
       object RefinedSealed:
         def f(x: T1 { def y: Int }) = x match
           case CB(_) => "CB"
           case _ => "other"
         def main(args: Array[String]): Unit = println(f(D()))
       ```

     - **Expected**: no E030 at 7:9, since the case is taken (the E121 at 8:9 is right).
     - **Observed**: `[E030] Match case Unreachable Warning` at 7:9, then the run prints `CB`.
     - **Evidence**: the warning contradicts the run; no upstream report searched.
     - **Checked**: 2026-12-27, reproduces on the JVM.
     - **scivolo**: no — E121 at 8:9 alone, `CB` (#1384).

188. **`case null` after a case of a child is called unreachable for `(T & M) | Null`, and is
     taken**: the space of the earlier type pattern covers `null` when the sealed type is an
     operand of an intersection.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 NullCase.scala`.

       ```scala
       // NullCase.scala
       sealed trait T1
       case class CB(x: Int) extends T1
       trait M
       object NullCase:
         def g(x: (T1 & M) | Null) = x match
           case _: CB => "CB"
           case null => "null"
           case _ => "other"
         def main(args: Array[String]): Unit = println(g(null))
       ```

     - **Expected**: no E030 at 8:9, since the case is taken (the E030 at 9:9 is right).
     - **Observed**: `[E030] Match case Unreachable Warning` at 8:9 and 9:9, then the run prints
       `null`.
     - **Evidence**: the warning contradicts the run; no upstream report searched.
     - **Checked**: 2026-12-27, reproduces on the JVM.
     - **scivolo**: no — E030 at 9:9 alone, `null` (#1384).

<!-- -->
193. **A macro cannot select a member of an argument whose opaque type is named by its path**: inside
     the object, `Ids.Id` conforms to `Int` only through `liftToThis`, so the pattern `'{ $y: Int }`
     matches, but the expansion selects `+` from the argument itself, whose type `Ids.Id` has no
     such member. In ordinary code `tryLiftToThis` casts the qualifier.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 .` in a directory of both files.

       ```scala
       // Mac.scala
       import scala.quoted.*
       object M:
         inline def inc[X](x: X): Int = ${ incI('x) }
         def incI[X: Type](x: Expr[X])(using Quotes): Expr[Int] = x match
           case '{ $y: Int } => '{ $y + 1 }
           case _ => '{ -1 }
       ```

       ```scala
       // Use.scala
       object Ids:
         opaque type Id = Int
         val x: Ids.Id = 4
         val y: Int = M.inc(x)
       object Use { def main(args: Array[String]): Unit = println(Ids.y) }
       ```

     - **Expected**: `5`, as with `val x: Id = 4`.
     - **Observed**: `undefined: Ids.x.+ # -1: TermRef(TermRef(ThisType(TypeRef(ThisType(
       TypeRef(NoPrefix,module class <empty>)),module class Ids$)),val x),+) at inlining`.
     - **Evidence**: a program refused for valid code of a macro; no upstream report searched.
     - **Checked**: 2026-12-27, reproduces with 3.9.0 and 3.10.1.
     - **scivolo**: no — prints `5` (case 3, #1393).

194. **A case of `Exp[F[A]]` with a bounded `F` is called unreachable, and is taken**: for the check
     `F[A]` stands for a type below `Iterable[X]` with the parameter `X` of `F` itself
     (`approximateParent`), which `List[Int]` is not.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 HkCase.scala`.

       ```scala
       // HkCase.scala
       sealed trait Exp[T]
       case class Lit(i: Int) extends Exp[Int]
       case class Lst(i: List[Int]) extends Exp[List[Int]]
       object HkCase:
         def g[F[X] <: Iterable[X], A](x: Exp[F[A]]) = x match
           case Lst(_) => "Lst"
           case _ => "other"
         def main(args: Array[String]): Unit = println(g[List, Int](Lst(Nil)))
       ```

     - **Expected**: no E030 at 7:9, since the case is taken (the E121 at 8:9 is right).
     - **Observed**: `[E030] Match case Unreachable Warning` at 7:9, then the run prints `Lst`.
     - **Evidence**: the warning contradicts the run; no upstream report searched.
     - **Checked**: 2026-12-27, reproduces on the JVM.
     - **scivolo**: no — no warning at 7:9, nor the one at 8:9, `Lst` (#1385).

<!-- -->
200. **A union of sequence types passed to Java varargs crashes the backend** (dotty 3.9.0,
     `ElimRepeated.adaptToArray`).
     - `elemType` of `Seq[Int] | List[String]` finds no base type `Seq[T]` and gives `NoType`,
       which becomes the type argument of `seqToArray` and the class of its `classOf`.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 bug.scala`

       ```scala
       @main def bug(): Unit =
         val ints: Seq[Int] = List(1, 2)
         val strings = List("x", "y")
         println(String.format("%s-%s", (if ints.isEmpty then ints else strings)*))
       ```

     - **Expected**: `x-y`.
     - **Observed**: compiler crash, `java.lang.AssertionError: an unexpected type representation
       reached the compiler backend while compiling …/bug.scala: NoType`.
     - **Checked**: 2026-12-27, reproduces on the JVM.
     - **scivolo**: no — the VM and the JVM print `x-y` (case 3, `tests/jvm/unionvarargs`).

201. **An array of a wildcard type passed on by an inline varargs parameter is cast to `Seq`**
     (dotty 3.9.0).
     - The compiled method casts the `Array[? <: String]` to `Seq`, before `Arrays.asList` is called.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 bug.scala`

       ```scala
       inline def chars(inline b: CharSequence*): java.util.List[CharSequence] =
         java.util.Arrays.asList[CharSequence](b*)

       @main def bug(): Unit =
         val a: Array[? <: String] = Array("a")
         println(chars(a*))
       ```

     - **Expected**: `[a]`, as for `val a: Array[String]`.
     - **Observed**: `java.lang.ClassCastException: class [Ljava.lang.String; cannot be cast to class
       scala.collection.immutable.Seq`.
     - **Evidence**: a program dotty accepts that fails at run time; no upstream report searched.
     - **Checked**: 2026-12-27, reproduces on the JVM.
     - **scivolo**: no — the VM and the JVM print `[a]` (case 3, `tests/jvm/unionvarargs`).

<!-- -->
204. **A search for a type member of a call without type arguments overflows the stack, and the
     candidate is dropped without an error**: the type variable of `of` ends up in its own bound, as
     a member of the value the call stands for; `isFullyDefined` instantiates it without end.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Members.scala`.

       ```scala
       // Members.scala
       trait N[T] { def n: String }
       trait Lo { given low: [T] => N[T] = new N[T] { def n = "low" } }
       object N extends Lo { given bool: N[Boolean] = new N[Boolean] { def n = "Boolean" } }
       class S[O] { type St }
       type W[T, O] = S[O] { type St = T }
       class In[T]
       def of[T, O](t: T, o: O): W[T, O] = new S[O] { type St = T }
       def q(s: S[Int]): In[s.St] = new In[s.St]
       def p[O](s: S[O]): In[s.St] = new In[s.St]
       def g[T](s: In[T])(using n: N[T]): String = n.n
       @main def Test(): Unit = println(g(q(of(true, 1))) + " " + g(p(of(true, 1))))
       ```

     - **Expected**: prints `Boolean Boolean`, as dotty does with `of[Boolean, Int](true, 1)`, and
       `Boolean` for `{ val w = of(true, 1); g(q(w)) }`.
     - **Observed**: prints `low Boolean`. With `-Xno-enrich-error-messages` the compiler dies with
       `java.lang.StackOverflowError`. `g(if true then q(of(true, 1)) else q(of(true, 1)))` is
       refused, `Recursion limit exceeded`.
     - **Evidence**: `isFullyDefined`, called for the candidate `bool`, instantiates `T` to its lower
       bound `(true : Boolean) | (?1 : W[T, Int])#St`, a part of which is `T`, and
       `ConstraintHandling.instanceType` calls itself without end. `handleRecursive` makes the
       `StackOverflowError` a `RecursionOverflow`, a `TypeError`, which `Typer.adapt` catches as an
       error of the candidate, so the search takes `low`. A larger stack (`-Xss64m`) only takes
       longer. No upstream report searched.
     - **Checked**: 2026-12-28, reproduces on the JVM.
     - **scivolo**: no: prints `Boolean Boolean` on the VM and the JVM, and `Boolean` for the
       variant with `if`.

205. **An inline argument `new C(x).a` becomes an argument of another parameter**: the inliner takes
     the arguments of the call by the positions of the class's fields, also for a secondary
     constructor and for several parameter clauses (`InlineReducer.reduceProjection`).
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Fields.scala`.

       ```scala
       // Fields.scala
       class Sec(val a: Int, val b: Int) { def this(x: Int) = this(x * 10, 9) }
       class Name(val a: Int) { def this(s: String) = this(s.length) }
       case class Two(a: Int)(val b: Int)
       object Fields:
         inline def id(inline x: Any): Any = x
         def main(args: Array[String]): Unit =
           println(id(new Sec(1).a))
           println(id(new Name("abc").a))
           println(id(Two(1)(2).a))
       ```

     - **Expected**: `10`, `3`, `1`, as without `id`.
     - **Observed**: `1`, `abc`, `2`.
     - **Evidence**: the value of an expression changes by passing it to `id`; an `Int` is a
       `String`. No upstream report searched.
     - **Checked**: 2026-12-28, reproduces on the JVM.
     - **scivolo**: no — `10`, `3`, `1` (#1418).

206. **A macro argument in code of `typeCheckErrors` has a position of the calling file**: where an
     inline method calls `typeCheckErrors`, the offsets in the checked code are read in the file of
     the call.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Mac.scala Checked.scala`.

       ```scala
       // Mac.scala
       import scala.quoted.*
       object Mac:
         inline def at(inline x: Any): Int = ${ impl('x) }
         def impl(x: Expr[Any])(using Quotes): Expr[Int] =
           import quotes.reflect.*
           report.errorAndAbort("at " + x.asTerm.pos.sourceCode, x.asTerm.pos)
       ```

       ```scala
       // Checked.scala
       import scala.compiletime.testing.*
       object Checked:
         inline def errors(inline code: String): List[Error] = typeCheckErrors(code)
         def show(es: List[Error]) = println(es.map(e => (e.message, e.lineContent)))
         def main(args: Array[String]): Unit =
           show(typeCheckErrors("Mac.at(1 + 2)"))
           show(errors("Mac.at(1 + 2)"))
       ```

     - **Expected**: `List((at Some(1 + 2),Mac.at(1 + 2)))` twice.
     - **Observed**: the second line is `List((at Some(ked.s),// Checked.scala))`.
     - **Evidence**: the text is no part of the checked code; no upstream report searched.
     - **Checked**: 2026-12-28, reproduces on the JVM.
     - **scivolo**: no — the same line twice (#1381).

207. **`Term.underlying` of a quote with a filled hole puts the empty hole back**: the symbol of a
     value in the quote keeps the definition read before the holes are filled.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Mac.scala Use.scala`.

       ```scala
       // Mac.scala
       import scala.quoted.*
       object Mac:
         inline def m(inline v: Int): Int = ${ impl('v) }
         def impl(v: Expr[Int])(using Quotes): Expr[Int] =
           import quotes.reflect.*
           '{ val r = $v; r + 1 }.asTerm.underlying.asExprOf[Int]
       ```

       ```scala
       // Use.scala
       @main def run(): Unit = println(Mac.m("ab".length))
       ```

     - **Expected**: `3`.
     - **Observed**: the compiler crashes: `java.lang.AssertionError: Unexpected tree in genLoad:
       Hole(true,0,List(),EmptyTree)`.
     - **Evidence**: a crash; the same tree without a hole, `'{ val r = "ab".length; r + 1 }`, gives
       `3`; no upstream report searched.
     - **Checked**: 2026-12-28, reproduces on the JVM.
     - **scivolo**: no — `3` (#1441).

208. **A pattern value of a trait in a suspended file gets another name in the trait than in a class
     of another file**: the file is typed again in the next run, where its `$N$` names get other
     numbers, while the class was compiled against those of the first run.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 .` with

       ```scala
       // M.scala
       import scala.quoted.*
       object M {
         def i(x: Expr[Int])(using Quotes): Expr[Int] = x
         inline def m(inline x: Int): Int = ${ i('x) }
       }
       ```

       ```scala
       // T.scala
       class Caller { def k = M.m(7) }
       object P { def pair: (Int, Int) = (1, 2) }
       trait T1 { val (x, y) = P.pair }
       ```

       ```scala
       // A.scala
       class E1 extends T1
       object Main { def main(args: Array[String]): Unit = println(E1().y) }
       ```

     - **Expected**: `2`.
     - **Observed**: `AbstractMethodError: Receiver class E1 does not define or inherit an
       implementation of the resolved method 'abstract void T1$_setter_$T1$$$4_$eq(scala.Tuple2)'
       of interface T1`.
     - **Evidence**: an accepted program fails at run time; with `Caller` in a file of its own it
       prints `2`; no upstream report searched.
     - **Checked**: 2026-12-28, reproduces on the JVM.
     - **scivolo**: no — `2` (#1500).

<!-- -->
210. **An element of type `Nothing` stored in a primitive array makes a class file the JVM refuses,
     or crashes the backend**: `genArrayOp` loads the value at its own type and stores it with the
     element's instruction.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Update.scala`.

       ```scala
       // Update.scala
       @main def Test(): Unit =
         val ints = Array(1)
         println(try { ints(0) = (??? : Nothing); "x" } catch case _: NotImplementedError => "nie")
       ```

     - **Expected**: prints `nie`, as with `Array("a")`.
     - **Observed**: `java.lang.VerifyError: Bad type on operand stack`, `Type
       'scala/runtime/Nothing$' (current frame, stack[2]) is not assignable to integer`. With
       `Array(1L)` the compiler fails: `Error while emitting Update$package$`, `Index -1 out of
       bounds for length 0`.
     - **Evidence**: a program dotty accepts that fails at run time; no upstream report searched.
     - **Checked**: 2026-12-28, reproduces with 3.9.0 and 3.10.1.
     - **scivolo**: no: prints `nie` on the VM and the JVM (#1459, `tests/jvm/nothingarrayupdates`).

<!-- -->

212. **`Term.underlyingArgument` uses the definitions of an argument twice without copying them**:
     the macro's result defines the same lazy value as the value of the argument beside it.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Mac.scala Use.scala`.

       ```scala
       // Mac.scala
       import scala.quoted.*
       object Mac:
         inline def m(v: Int): Int = ${ impl('v) }
         def impl(v: Expr[Int])(using Quotes): Expr[Int] =
           import quotes.reflect.*
           '{ lazy val f = $v; f + f }.asTerm.underlyingArgument.asExprOf[Int]
       ```

       ```scala
       // Use.scala
       def t(i: Int): Int = { print(s"$i "); i }
       @main def run(): Unit = println(Mac.m { lazy val a = t(6); a + a })
       ```

     - **Expected**: `6 6 24`, as with `val a`: the argument is evaluated for its value and in `f`.
     - **Observed**: the compiler crashes in `genBCode`: `java.util.NoSuchElementException: key not
       found: val a$lzy2`. With `inline def m(v: => Int)` and `val a` it crashes in `lambdaLift`:
       `Could not find proxy for val a: Int`.
     - **Evidence**: a crash; `val a` gives the expected output; no upstream report searched.
     - **Checked**: 2026-12-28, reproduces on the JVM.
     - **scivolo**: no — `6 6 24`, and `6 24` for `v: => Int` with `val a` (#1464).

213. **`NotGiven[T]` and `NotGiven[NotGiven[T]]` are both given where `T` is itself a `NotGiven`**: the
     search for a `NotGiven` inside another one is not negated, so its ambiguity counts as a failure.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Nested.scala`.

       ```scala
       // Nested.scala
       import scala.util.NotGiven
       trait P[R]
       object P { given P[String] = new P[String] {} }
       def ng[R](using n: NotGiven[R] = null): Boolean = n != null
       @main def run(): Unit =
         println((ng[P[String]], ng[NotGiven[P[String]]], ng[NotGiven[NotGiven[P[String]]]]))
       ```

     - **Expected**: `(false,true,false)`: `NotGiven[C]` is given exactly where the search for `C` fails.
     - **Observed**: `(false,true,true)`: `NotGiven[NotGiven[P[String]]]` is given, and so is its negation.
     - **Evidence**: a contradiction with the documentation of `scala.util.NotGiven`. The argument of
       `NotGiven.amb1[T](using T)` is searched with the type variable `T <: NotGiven[...]` as expected
       type, whose `wildProto` is a `WildcardType` without a class, so `ImplicitSearch.isNotGiven` is
       false. The search then takes `default`, `amb1` and `amb2` for ordinary givens: `amb1` and `amb2` of
       the innermost `NotGiven` are ambiguous, and `healAmbiguous` in `searchImplicit` passes that on
       instead of trying `default`, so the middle `NotGiven` fails (traced with a `println` in
       `tryImplicit`). No upstream report searched.
     - **Checked**: 2026-12-28, reproduces on the JVM.
     - **scivolo**: no — `(false,true,false)` (#1508).

214. **An override of a method with a `throws` result is not called through its base class**: it gets
     another name in the class file and no bridge.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Throws.scala`.

       ```scala
       // Throws.scala
       //> using options -experimental
       import scala.language.experimental.saferExceptions
       class E extends Exception
       class Base { def t(x: Int): Int throws E = x }
       class Sub extends Base { override def t(x: Int): Int throws E = x * 2 }
       object Main { def main(args: Array[String]): Unit =
         try println((new Sub: Base).t(2)) catch case _: E => println("E") }
       ```

     - **Expected**: `4`: `Sub.t` overrides `Base.t`.
     - **Observed**: `2`. `Base` has the method `t(int)`, `Sub` only `t$direct(int)`.
     - **Evidence**: a wrong result: overriding without dynamic dispatch. `Erasure.erasedName` gives the `$direct`
       name to a method that overrides, not to the one of the class it overrides. No upstream report
       searched.
     - **Checked**: 2026-12-29, reproduces on the JVM.
     - **scivolo**: no — `4` (#1549).

215. **A super call of an outer class to a method with a context function result crashes the compiler**.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Super.scala`.

       ```scala
       // Super.scala
       class Outer { def m(x: Int): Int ?=> Int = x + summon[Int] }
       class C extends Outer {
         override def m(x: Int): Int ?=> Int = -1
         class In { def q: Int = C.super.m(1)(using 3) }
       }
       object Main { def main(args: Array[String]): Unit = { val c = new C; println(new c.In().q) } }
       ```

     - **Expected**: `4`.
     - **Observed**: the compiler crashes: `assertion failed: bad adapt for super[Outer].m(x): (x$0: Int): Int`.
     - **Evidence**: a crash; no upstream report searched.
     - **Checked**: 2026-12-29, reproduces on the JVM.
     - **scivolo**: no — `4` (#1549).

216. **A method of a value class with a context function result crashes the compiler**.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Value.scala`.

       ```scala
       // Value.scala
       class V(val x: Int) extends AnyVal { def m(y: Int): Int ?=> Int = x + y + summon[Int] }
       object Main { def main(args: Array[String]): Unit = println(new V(1).m(2)(using 3)) }
       ```

     - **Expected**: `6`.
     - **Observed**: the compiler crashes in `erasure`: `scala.MatchError: Apply(Apply(Ident(m$extension),…` in
       `Erasure.Typer.skipContextClosures`.
     - **Evidence**: a crash; no upstream report searched.
     - **Checked**: 2026-12-29, reproduces on the JVM.
     - **scivolo**: refuses the program: `the JVM backend does not support a call of a function value` (d1ccc6132).

217. **A method reference for a function of a by-name tuple throws at run time**.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 ByNameTuple.scala`.

       ```scala
       // ByNameTuple.scala
       def m(f: (=> (Int, String)) => Int): Any = f((1, "xx"))
       def plus(a: Int, b: String): Int = a + b.length
       @main def Main() = println(m(plus))
       ```

     - **Expected**: an error, `Parameter untupling cannot be used for call-by-name parameters`, as for a lambda,
       or `3`.
     - **Observed**: compiles and throws `ClassCastException: class …$$Lambda cannot be cast to class scala.Tuple2`.
     - **Evidence**: an accepted program that fails with a cast it does not contain. No upstream report searched.
     - **Checked**: 2026-12-29, reproduces on the JVM.
     - **scivolo**: no — refused with the message above (d1ccc6132).

218. **A polymorphic method for an overloaded SAM type of primitives throws at run time**.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 PolySam.scala`.

       ```scala
       // PolySam.scala
       trait Sam2 { def run(x: Int, y: String): Int }
       object O { def m(f: Sam2): Any = f.run(1, "xx"); def m(f: String): Any = "string" }
       def poly[X, Y](a: X, b: Y): Int = 9
       @main def Main() = println(O.m(poly))
       ```

     - **Expected**: `9`.
     - **Observed**: compiles and throws `BootstrapMethodError`, caused by `LambdaConversionException: Type mismatch for
       dynamic parameter 0: class java.lang.Object is not a subtype of int`.
     - **Evidence**: an accepted program that fails at run time. No upstream report searched.
     - **Checked**: 2026-12-29, reproduces on the JVM.
     - **scivolo**: no — `9` (d1ccc6132).

219. **A library method whose result is a match type of a context function crashes the compiler**.
     - **Reproduce**: `scala-cli compile --server=false -S 3.9.0 Lib.scala --compile-output lib`, then
       `scala-cli run --server=false -S 3.9.0 --jar lib Use.scala`.

       ```scala
       // Lib.scala
       type Mt[X] = X match { case Int => Int ?=> Int }
       trait Many { def mt(x: Int): Mt[Int] = x * summon[Int] }
       ```

       ```scala
       // Use.scala
       class D extends Many
       object Main { def main(args: Array[String]): Unit = println(new D().mt(2)(using 3)) }
       ```

     - **Expected**: `6`.
     - **Observed**: the second compile crashes in `erasure`: `scala.MatchError: AppliedType(…Mt…)` in
       `ContextFunctionResults.integrateContextResults`.
     - **Evidence**: a crash; no upstream report searched.
     - **Checked**: 2026-12-29, reproduces on the JVM.
     - **scivolo**: no — `6` (#1549).

220. **Named arguments of an overloaded method in another order are refused beside a function argument**.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Named.scala`.

       ```scala
       // Named.scala
       def o(f: Int => Int, s: String): String = "i" + f(1)
       def o(f: Int => Int, s: Int): String = "j" + f(1)
       def g(x: Int): Int = x
       @main def Main() = println(o(s = "a", f = g))
       ```

     - **Expected**: `i1`, as with `o(f = g, s = "a")`.
     - **Observed**: E134, `None of the overloaded alternatives of method o … match arguments
       (scala.collection.immutable.WrappedString, Int => Int)`.
     - **Evidence**: the order of named arguments must not matter. `Applications.pretypeArgs` types each
       argument against the parameter at its position, so `"a"` is converted to a function. No upstream
       report searched.
     - **Checked**: 2026-12-29, reproduces on the JVM.
     - **scivolo**: no — `i1` (a65849e8a).

221. **A member selected through a conversion that has an extension method of that name is dropped**.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Both.scala`.

       ```scala
       // Both.scala
       import scala.language.implicitConversions
       class A
       class R { def go: String = "conv"; override def toString = "an R" }
       class Both extends Conversion[A, R] { def apply(a: A): R = R(); extension (i: Int) def go: String = "ext" }
       given b: Both = Both()
       @main def Main(): Unit = println(A().go)
       ```

     - **Expected**: `conv`; the extension method takes an `Int`.
     - **Observed**: `an R`, the converted value without `.go`. As `val s: String = A().go` it is refused.
     - **Evidence**: a wrong value without an error. `Implicits.typedImplicit` marks the result of the
       conversion with `cand.isExtension`, and `Typer` returns such a result without the selection. No
       upstream report searched.
     - **Checked**: 2026-12-29, reproduces on the JVM.
     - **scivolo**: no — `conv` (4c71af522).

222. **Two givens with an extension method of the same name crash the compiler if one takes more arguments**.
     - **Reproduce**: `scala-cli compile --server=false -S 3.9.0 Ext.scala`.

       ```scala
       // Ext.scala
       class R
       trait E1 { extension (i: Int) def foo: R = new R }
       trait E2 { extension (i: Int) def foo(x: Int): R = new R }
       object Test {
         given ext: E1 = new E1 {}
         given ext2: E2 = new E2 {}
         val x = 1.foo
       }
       ```

     - **Expected**: it compiles, or an error for an ambiguity.
     - **Observed**: `scala.MatchError: AppliedType(…Function1…)` in `stripExtension` (`Implicits.scala:1419`).
     - **Evidence**: a crash. `disambiguate` expects a method reference in both results, but `1.foo` of
       `E2` is already a function value. No upstream report searched.
     - **Checked**: 2026-12-29, reproduces on the JVM.
     - **scivolo**: no crash; refused as `ambiguous implicit conversions` (2d58c4252).

223. **A `final lazy val` of a constant type in a trait is computed at each use**.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Twice.scala`.

       ```scala
       // Twice.scala
       trait A { def x: Int }
       trait T extends A { final lazy val x: 1 = { println("computed"); 1 } }
       class C extends T
       @main def Main(): Unit = {
         val a: A = new C
         println(a.x + a.x)
       }
       ```

     - **Expected**: `computed`, `2`; a lazy value is computed once.
     - **Observed**: `computed`, `computed`, `2`.
     - **Evidence**: contradicts the specification of lazy values. No upstream report searched.
     - **Checked**: 2026-12-30, reproduces on the JVM.
     - **scivolo**: no — `computed`, `2` (3db7bd0dc).

224. **Values of two opaque types of a value class lose the class in one list**.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Lib.scala Main.scala`.

       ```scala
       // Lib.scala
       package lib
       class Meter(val i: Int) extends AnyVal { override def toString = "m" + i }
       object O {
         opaque type T = Meter
         opaque type U = Meter
         def t(i: Int): T = new Meter(i)
         def u(i: Int): U = new Meter(i)
       }

       // Main.scala
       object Main {
         def main(args: Array[String]): Unit = println(List(lib.O.t(4), lib.O.u(1)).map(_.toString))
       }
       ```

     - **Expected**: `List(m4, m1)`, as for `List(lib.O.t(4))`.
     - **Observed**: `List(4, 1)`; the values are boxed as `Integer`, not as `Meter`. The same if
       `Lib.scala` is compiled first.
     - **Evidence**: a wrong value without an error. No upstream report searched.
     - **Checked**: 2026-12-30, reproduces on the JVM.
     - **scivolo**: no — `List(m4, m1)` (a572dedc7).

225. **The generic signature of a member names a type parameter by its `@targetName`**, which the class
     signature does not declare.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Box.scala`.

       ```scala
       // Box.scala
       import scala.annotation.targetName
       class Box[@targetName("U") T](val x: T)
       @main def run(): Unit = println(classOf[Box[?]].getMethod("x").getGenericReturnType)
       ```

     - **Expected**: `T`.
     - **Observed**: `null`; the class declares `<T:…>`, the method returns `TU;`.
     - **Evidence**: an undeclared type variable in a class file. No upstream report searched.
     - **Checked**: 2026-12-30, reproduces on the JVM.
     - **scivolo**: no — `T`.

226. **The type of an `if` over two calls with a dependent result refers to itself**, and the general
     given is taken for it.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Branches.scala`.

       ```scala
       // Branches.scala
       trait Name[T] { def n: String }
       trait Low { given low: [T] => Name[T] = new Name[T] { def n = "other" } }
       object Name extends Low { given int: Name[Int] = new Name[Int] { def n = "Int" } }
       class S { type St; def get: St = null.asInstanceOf[St] }
       type W[T] = S { type St = T }
       def of[T](t: T): W[T] = new S { type St = T; override def get: T = t }
       def open(s: S): s.St = s.get
       def name[T](t: T)(using n: Name[T]): String = n.n
       @main def run(): Unit =
         println(name(if true then open(of(1)) else open(of(1))))
         println(name(if true then open(of[Int](1)) else open(of(1))))
       ```

     - **Expected**: `Int`, `Int`; both branches have the type `Int`.
     - **Observed**: `other`, `Int`. It is `Int` twice if the first branch is `open(of[Int](1))`, or if the
       result type of `of` is written `S { type St = T }` instead of its alias. `two(open(of(1)),
       open(of(1)))` with `def two[T](a: T, b: T): T = a` is refused with `Recursion limit exceeded`.
     - **Evidence**: a wrong given without an error, which depends on whether an alias is written. The
       printers `typr` and `constr` show the type variable `T` of the second `of` instantiated to
       `Int | (?2 : W[T])#St`: a type defined by itself. No upstream report searched.
     - **Checked**: 2026-12-31, reproduces on the JVM.
     - **scivolo**: no — `Int`, `Int`, and `two` compiles.

227. **A given of another kind is found for a contravariant type class**.
     - **Reproduce**: `scala-cli run --server=false -S 3.9.0 Kinds.scala`.

       ```scala
       // Kinds.scala
       class M[-T](val n: String)
       trait Lo { given low: [T] => M[T] = M("low") }
       object M extends Lo { given two: [F[+_, +_], A, B] => M[F[A, B]] = M("two") }
       trait K[+A, +CC[_]]
       trait Pair[+A, +B]
       trait Other[+A] extends K[A, List]
       trait Fitting[+A] extends Pair[A, Int]
       trait Simple[+A]
       def found[T](using m: M[T]): String = m.n

       @main def run(): Unit =
         println(found[Other[Int]])
         println(found[Fitting[Int]])
         println(found[Simple[Int]])
       ```

     - **Expected**: `low`, `two`, `low`.
     - **Observed**: `two`, `two`, `low`. The same for `M[Vector[String]]`, but not for `M[Option[String]]`.
     - **Evidence**: `two` is taken since `K[Int, List]` is compared with `F[A, B]` although `CC` is a type
       constructor and `B` is not; written out, `M.two[K, Int, List]` is refused (E057, E141). The type
       variables then become `two[[_, _] =>> Any, Any, Any]` (`-Xprint:typer`), which would fit
       `Simple[Int]` too, where the general given is taken. No upstream report searched.
     - **Checked**: 2026-12-31, reproduces on the JVM.
     - **scivolo**: no — `low`, `two`, `low`.
