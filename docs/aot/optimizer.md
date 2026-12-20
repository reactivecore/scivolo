# The release optimizer of scivolo-aot

How `scivolo-aot --mode release-fast|release-size|release-full` makes programs faster, for readers
who know how programs run but not how compilers are built. The decisions and their alternatives are
in [ADR 0163](../adr/0163-nir-optimizer-of-release-builds.md) and
[ADR 0164](../adr/0164-exceptions-stay-flags-in-release-builds.md), measured times in
[performance.md](../performance.md#native-executables-against-scala-native).

## The idea in one example

```scala
object offsets {
  def twice(f: Int => Int, x: Int): Int = f(f(x))

  @noinline def shifted(x: Int, offset: Int): Int = twice(y => y + offset, x)

  def main(args: Array[String]): Unit = println(shifted(args.length, 20))
}
```

Taken literally, `shifted` does a lot: it creates an object for the function `y => y + offset`,
stores `offset` in it, calls `twice`, which twice looks up the method `apply` of an object it knows
nothing about and calls it, and `apply` loads `offset` again. A debug build does just that. The
programmer only meant `x + offset + offset`, and that is what `release-full` makes of it (arm64):

```asm
shifted:
    stp  x29, x30, [sp, #-0x10]!   ; enter
    mov  x29, sp
    add  w4, w1, w2                ; x + offset
    add  w0, w4, w2                ;   + offset
    ldp  x29, x30, [sp], #0x10     ; leave
    ret
```

No single clever step does this. Several simple ones do, each making the next possible:

1. `twice` is copied into `shifted` (**inlining**). Now both calls of `f` are next to the place
   where `f` is created.
2. So the class of `f` is known, and with it the method that runs: the lookup becomes a **direct call**.
3. That method is small, so it is inlined as well.
4. It loads the field `offset` of an object created a few lines above: the **load becomes the value**.
5. Nobody uses the function object any more: it is **not created**.

Scala code is full of such small methods, functions, boxes and generic interfaces, the collections
above all. Removing their cost is the purpose of the optimizer.

## Where it sits

```
Scala source → NIR ──────────────────────────────→ Cranelift → machine code     debug
Scala source → NIR → what is reached? → optimizer → Cranelift → machine code     release
```

- **NIR** is Scala Native's intermediate code: methods made of simple instructions ("call", "load
  field", "jump"), but still with classes, fields and virtual calls.
- **Cranelift** is the code generator. It chooses registers and machine instructions and optimizes
  *inside one method*: common subexpressions, constants, unused results. It does not know what a
  class is, and once a virtual call has become loads from a table, nobody can tell its target.
- So everything that needs to know about Scala happens before, on NIR
  (`crates/aot/src/optimize/`). A few steps that concern machine code are in the translation to
  Cranelift (`crates/aot/src/codegen/`).

## Knowing the whole program

An executable is a *closed world*: no class can be added after the build. A release build uses that by
going over the program twice.

1. **First pass:** starts at `main`, follows every call and notes which methods, classes and
   modules (`object`s) can be reached, and which classes ever get an instance. It generates nothing.
2. **Second pass:** optimizes and compiles, relying on these facts. As optimized code needs less, it
   reaches fewer methods: in the example about 2,900 functions are compiled instead of 7,400.

If the second pass found a class with instances the first did not see, the facts would be wrong; the
build then stops with an error rather than making a wrong program.

## The steps

### Direct calls (devirtualization)

`shape.area` may mean a different method for each class. If only one can be meant, the lookup is not
needed. That is so if

- the exact class is known, as the object was created here, or
- all classes *that have instances in this program* share the method. In a library with ten
  implementations of a trait of which the program uses one, every call is direct.

If the target stays open, a call through a class reads a table, as in C++. A call through a trait is
harder, as a class can have any number of traits; debug builds search for the method. Release builds
give each trait method a slot such that no two methods collide in any class of the program, so the
call is three loads and no search.

### Inlining

The call is replaced by the body of the method. This saves the call, but the real gain is what the
caller knows about the arguments, as in the example. Methods are optimized *callees first*, so what
is copied is already small. Copying too much makes programs large and slow, so there are limits, taken
from Scala Native:

| | release-size | release-fast | release-full |
|---|:---:|:---:|:---:|
| small methods (up to 12 instructions), constructors, `@alwaysinline` | yes | yes | yes |
| methods marked `@inline` | | yes | yes |
| methods that are given an object just created, such as a function | | | yes |

Except for `@alwaysinline`, a method of more than 256 instructions is not inlined, nor is anything into
one that has grown beyond 2,048. `@noinline` is respected. Constructors of exceptions are not inlined
either, as a stack trace leaves out their frames and starts at their caller.

### Objects that need not exist (escape analysis)

Two questions are asked about each object a method creates:

- **Do we know what is in it?** A field that only its constructor sets (a `val`, a parameter, what a
  function captures) keeps its value. Reading it later gives the value stored, without a load.
- **Does anybody else see it?** If the object is not passed on, stored, returned, compared or locked,
  its fields can as well be local variables. The object is then not created, which also saves work
  for the garbage collector.

What becomes known this way may make further calls direct, so inlining and this step are
repeated, up to four times.

### Boxes

Generic code handles an `Int` as an object (a *box*). Inlining often brings the two halves
together: a value is boxed to be passed to a generic method and unboxed there. The unboxing is then
replaced by the original value, and a box nobody reads is not made.

### Questions with a known answer

- A type test (`case s: Square`) that every possible object passes, or none, is decided at build time, and
  the code for the other answer disappears.
- The same holds for conditions on constants. Where several branches meet again and all of them give a
  variable the same value, that value is known from there on.
- In `if (a && b)`, each part jumps straight to its target instead of computing a `Boolean` that is
  tested again.
- A null check is left out where the object was created here, is `this`, or has been checked before. All
  others stay: a call on `null` throws a `NullPointerException` in release builds too.

### Modules

A Scala `object` is created at its first use, so each use has to ask whether that has happened.

- An `object` without fields whose constructor does nothing becomes part of the executable's data.
- One whose constructor only creates and fills objects of its own is created when the program starts.
  Nobody can notice the difference, and each use is one load.

### Close to the machine

These steps are made in the translation to Cranelift:

- **Choices without a jump:** `if (a < b) a else b` computes both sides and picks one, so there is
  no jump whose direction the processor could predict wrongly.
- **Allocation without a call:** an object of up to 64 bytes is cut from the memory block the thread
  already owns; the collector is called only when the block is full.
- **Checks made once:** null checks and module uses that all ways to a place have passed are not
  repeated.
- **Alignment:** functions start at multiples of 32 bytes (not in `release-size`), as the speed of a
  hot loop otherwise depends on the code in front of it.

## What stays the same

- **The meaning of the program.** An optimization that could change a result, an exception or the order
  of effects is not made. This does not cover casts that are undefined in Scala Native too, e.g. an array
  cast to another element type and then used as such.
- **Exceptions** are a flag that is checked after each call. Doing without the checks gained 5 %
  at most in the benchmarks (ADR 0164); inlining removes most of them along with the calls.
- **Stack traces lack inlined methods**, as with Scala Native: their frames do not exist. The lines
  shown are those of the call.

## What it costs

- Building takes longer: for the benchmark `collections` 0.95 s (`release-full`) or 0.78 s
  (`release-fast`) instead of 0.68 s (macOS arm64).
- The executables are smaller nevertheless, as unused code disappears: 6.5 and 5.3 MB instead of 7.5 MB.

## How we know that it is right

- When `scivolo-aot` itself is a debug build, it checks the NIR of each method after every step: each
  value is defined before it is used, each jump leads to a block that exists and takes as many values.
- The test programs have to print the expected output with `release-full` too, but for the
  stack traces: `just aot-src-all release-full`.
- Random programs were compared in all modes, a part of them with the JVM too.
- `just ci-aot-bench` (CI job `aot-bench:linux`) compares the speed with Scala Native's `release-full`.

## Looking at the result

Save the example as `tmp/offsets/offsets.scala`, then (`aot-disasm` needs macOS):

```sh
scivolo-aot --mode release-full -o tmp/offsets/offsets tmp/offsets/offsets.scala
just aot-disasm tmp/offsets/offsets 'offsets.*shifted'      # prints the name of the file it writes
```

`twice` no longer exists in this executable. With `--mode debug` it does, with both calls
(`'offsets.*twice'`).

## Where to read on in the code

| Topic | File in `crates/aot/src/` |
|---|---|
| Order of the steps | `optimize/mod.rs` |
| Classes with instances, targets of calls, known type tests | `optimize/closed_world.rs` |
| What is inlined | `optimize/candidates.rs` |
| Inlining itself, boxes, what is known about values | `optimize/inliner/` |
| Objects that need not exist | `optimize/objects/` |
| Conditions of several parts | `optimize/conditions.rs` |
| Slots of trait methods | `optimize/interface_slots.rs` |
| Modules | `optimize/facts.rs`, `codegen/constant_modules.rs` |
| Checks made once | `codegen/flow/` |
| Choices, allocation | `codegen/selects.rs`, `codegen/allocation.rs` |
| The check after each step | `optimize/verify.rs` |
