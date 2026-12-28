# Performance

State of the VM's speed, how to measure it, compile speed against scalac, and the ideas not yet
done, roughly in order of expected gain per effort.

## Measuring

```sh
just bench cpu                     # wall time of tests/programs/cpu (sort + fib)
just bench-base OLD/scivolo cpu     # alternating runs of an older build and the current one
just vm-profile cpu                # call and instruction counts; `just script-profile FILE`
python3 scripts/profile.py cpu     # native profile (macOS `sample`)
```

## Where it stands (M4 Pro, release, minima)

| Program | scivolo | Scala Native binary | notes |
|---|---:|---:|---|
| hello | 7.9 ms | 5 ms | runtime initialization |
| moderate | 17 ms | 5 ms | |
| fib 30 | 48 ms | 7 ms | 2.7M calls; the recursion is inlined one level |
| loops 100 | 2.8 s | 0.8 s | 10⁷-iteration sum and Collatz up to 10⁶, ≈130M loop iterations |
| cpu | 0.26 s | 22 ms | fib 30 and a sort through a boxed comparator chain |

From the heap snapshot (ADR 0034): hello 7.5 ms, moderate 16.6 ms. Editing and then running
`moderate.scala` through the own frontend takes 48 ms (`just bench-edit`). Reference points:
scala-cli with warm Bloop 290–520 ms (1–2 s without it), python3 startup 18 ms, CPython on
`cpu.scala` 113 ms.

What makes it fast: lowered code with per-site caches, fused instructions, frame-less getters
and forwarders, tier-up with devirtualization, guarded speculation and inlining (ADR 0006),
and `Int`/`Long` operations resolved when lowered (`ops/int.rs`).

Measured and not pursued: virtual call sites that change target are rare (a few dozen target
changes per run of `cpu` or `moderate`, none in hot loops), so guarded inlining of a second
target would not pay; moving block-parameter moves out of `Target` into one table per method
gained nothing. The `Rc<Code>` clone per call stays: one non-atomic increment and decrement,
and it keeps the code alive while tier-up replaces it.

Generic `==` (`BoxesRunTime.equals`) is never inlined; its call compares two references
or two `java.lang` boxes of one class directly (`Instr::BoxedEquals`), which made building a
`ListSet` of boxed `Int`s 3× faster.

## Native executables against Scala Native

`just ci-aot-bench` (CI: `aot-bench:linux`) builds `tests/aot-bench` with `scivolo-aot` and with Scala
Native 0.5.13 `release-full` and runs them in turn. Least CPU time of `--mode release-full` relative to
Scala Native's, below 1 is faster:

| Program | Linux x86-64 (Ryzen 9 5950X) | macOS arm64 (M4) |
|---|---:|---:|
| alloc | 0.85 | 0.63 |
| calls | 0.98 | 1.01 |
| loops | 1.28 | 1.08 |
| collections | 0.98 | 0.96 |
| – pipeline | 1.02 | 0.95 |
| – groups (`HashMap`) | 0.98 | 1.29 |
| – lists | 1.02 | 0.90 |
| – ranges | 0.77 | 0.85 |
| – sorting | 1.05 | 1.05 |
| vspawn (virtual threads) | 1.17 | 1.08 |

Scala Native leaves out thread support in programs that start no system threads, `scivolo-aot` keeps it.

## Compiler instructions

`projects-dist:linux` runs `just instructions`: the CPU instructions of the release `scivolo-jvm` (one
thread, counted by valgrind) for a one-line program, tasty-core and upickle-core against
`tests/instructions.tsv`. The job prints the table with its own values; a commit that needs more on
purpose, or fewer, puts them into the file. So does a change of the CI image (Rust, libc, JDK 17).

## Compile speed against scalac

`scivolo-jvm --timings-json FILE` writes where a run's time goes: the wall time per stage, the self
time of each phase per source file and class (a definition completed on demand is charged to its
own class), and counters of subtype checks, implicit searches, completions and inline expansions.

`just bench-compile [CODEBASE] [RUNS]` compiles each codebase as one unit, with the same sources
and classpath, by `scivolo-jvm`, `scivolo-lower` and scalac 3.9.0 on a fresh JVM (cold) and in
one JVM after three compilations (warm, as a compile server). Minima of 3 runs, M4 Pro, release,
on a shared machine; CPU is user + sys, so scalac's includes its JIT and GC threads.

| codebase | files | tool | refused | wall s | CPU s | peak RSS MB |
|---|--:|---|--:|--:|--:|--:|
| tasty-core | 8 | scivolo-jvm | 0 | 0.08 | 0.08 | 42 |
| | | scivolo-lower | 0 | 0.07 | 0.07 | 38 |
| | | scalac cold | | 1.79 | 6.75 | 284 |
| | | scalac warm | | 0.19 | 0.84 | 566 |
| upickle-core 4.4.3 | 27 | scivolo-jvm | 0 | 0.26 | 0.23 | 56 |
| | | scivolo-lower | 0 | 0.20 | 0.19 | 54 |
| | | scalac cold | | 3.56 | 12.80 | 318 |
| | | scalac warm | | 0.44 | 1.94 | 625 |
| Scala's library (JVM) | 649 | scivolo-jvm | 21 | 25.9 | 25.3 | 735 |
| | | scalac cold | | 16.7 | 74.8 | 1,388 |
| | | scalac warm | | 6.4 | 10.6 | 2,163 |
| javalib (Native) | 601 | scivolo-lower | 2 | 84.9 | 84.9 | 2,174 |
| | | scalac cold | | 11.1 | 48.6 | 845 |
| | | scalac warm | | 3.3 | 5.4 | 1,541 |
| Scala 3 compiler (JVM) | 587 | scivolo-jvm | 0 | 22.6 | 23.1 | 921 |
| | | scalac cold | | 30.5 | 113.9 | 1,751 |
| | | scalac warm | | 11.85 | 21.6 | 2,369 |

- Against cold scalac, scivolo is 13–24× faster in wall time on tasty-core and upickle-core
  (minima of 5 runs on a quiet machine). Against warm scalac, tasty-core is 2.3× (`scivolo-jvm`)
  and 2.6× (`scivolo-lower`) faster in wall time and 10–11× in CPU time; upickle-core is 1.7×
  and 2.2× in wall time and 8–10× in CPU time (`scivolo-jvm`: 3.44 G instructions retired),
  `scivolo-jvm` below the 2× goal (#248); #249 (Scala's library)
  and #250 (javalib) name the hot spots of the others.
- Scala's library: `scivolo-jvm` compiles the 649 files as one unit on a loaded machine (306 G
  instructions retired); 21 files are refused (10 for capture sets, 3 quotes under capture
  checking, 8 typer gaps of the whole unit) and each refusal round types the unit again, 3
  typings in all (#249). scalac compiles its Scala and Java sources as one unit: its rows are
  not comparable.
- The Scala 3 compiler: `scivolo-jvm` types its 587 files once, single-threaded, 1.35× faster
  in wall time than cold scalac and 4.9× less CPU (best of 5 on a quiet machine;
  peak RSS from the earlier run); warm scalac is 1.9× faster in wall time.
- javalib's two refused files are left out after one typing of the unit (127.6 s CPU on a
  loaded machine), and scalac compiles it to class files without Scala Native's plugin: its
  rows are not comparable either.

## Ideas

1. **Deeper inlining** (ADR 0006 does small callees after tier-up): larger callees on hot
   paths.
2. **More superinstructions**, chosen with `SCIVOLO_PROFILE` instruction counts: a load or an
   operation fused with the branch or store after it. Removes one dispatch and one slot
   write each.
3. **Operand specialization.** `arg()` matches three operand kinds on every read. Emit
   variants per operand kind (slot/slot, slot/imm), or convert all constants into
   preloaded frame slots so every operand is a slot index.
4. **Closure compilation**: each instruction becomes a boxed closure
   that captures resolved operands, and the dispatch `match` goes away. Reported gains are
   1.3–2× over a match-based loop. Larger rewrite; combine with 2 and 3.
5. **Unwind handling off the hot path** for calls and stores: they still go through
   `compute`, which records the pc and returns a `Flow` per instruction.
6. **Baseline JIT with Cranelift** (#13): translate hot lowered methods to machine
   code. Largest gain (10×+ on loops) and largest effort. Only worth it after 1–4 show their
   limits.
7. **Startup:** the library image and lazy decoding (ADR 0005), and the heap snapshot of the
   initialized runtime (ADR 0034). What remains for hello: ~2 ms process start, ~1.4 ms
   decoding the 1,093 definitions it uses, ~1.6 ms lowering 736 methods, ~1 ms laying out
   classes. Next: decoded definitions and lowered code in the snapshot too.
8. **Allocation:** boxing in generic collections allocates an `Integer` per element. Cache
   small boxed values the way `Integer.valueOf` does on the JVM (javalib may already do it;
   check).
9. **Exceptions:** every new `Throwable` snapshots up to 1,024 frames through the unwind
   externs (one native call per frame) and builds `StackTraceElement`s lazily. Code that throws
   in loops pays for it; a native `currentRawStackTrace` returning the snapshot as one array
   would cut the calls.
