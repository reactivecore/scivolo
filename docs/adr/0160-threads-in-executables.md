# ADR 0160 — Threads in executables

Status: accepted · Date: 2026-12-15

## Context
Executables were single-threaded (ADR 0028): `Thread.start` stopped the program, so they got no
parallel speed-up. Scala Native's C runtime has a multithreaded build: a lock word in each object,
a collector that stops every thread at safepoints, and `Thread`, monitors and module initialization
written for it. The interpreter stays on green threads (ADR 0003, #596).

## Decision
- **OS threads by default:** a `Thread` of an executable is an OS thread, as in Scala Native, whose
  `multithreading` setting defaults to true. `scivolo-aot --no-multithreading` builds the old
  single-threaded executable for one release; then it goes, and with it the single-threaded runtime.
- **Thread state:** each thread has its own state (exception slot, stack bounds, current `Thread`),
  reached through the pinned register of ADR 0028.
- **Object header per build:** the compiler lays out objects with or without the lock word, as the
  executable's runtime expects; the macro VM in the same process keeps its header without one.
- **Two runtimes:** the single- and the multithreaded build of the same C sources; the VM's shared
  library stays single-threaded.
- **Safepoints:** compiled code polls the collector's stop flag where Scala Native's code does
  without yieldpoint traps: at the entry of a function that calls and before a backward jump. A call
  of a `@blocking` extern runs unmanaged, so collections go on while it blocks.
- **Calls from C:** a function C calls runs in Scala Native's managed scope, so a callback during a
  `@blocking` call or on a thread C created takes part in collections, and such a thread gets a
  `Thread` of its own.
- **Module initialization and memory order:** as Scala Native's multithreaded code generator, but a
  virtual thread stays on its carrier while it constructs a module or waits for one: the two
  functions `module_load.c` calls for it run in a managed scope, which pins a virtual thread.
- **Wait of a virtual thread for a module:** our C entry of the wait (`c/module_wait.c`) lets a
  virtual thread spin with back-off (yields, then sleeps up to 1 ms) until the construction ends,
  and calls Scala Native's wait only for a failed one; a platform thread waits in Scala Native's.
  A pinned virtual thread in Scala Native's `Object.wait` loses wake-ups and recurses through nested
  loads (#1043, `docs/upstream-bugs.md` 83).
- **Blocking calls of virtual threads:** in a program that creates virtual threads a call of a
  `@blocking` extern is between `Blocker.begin` and `end`, as in Scala Native, so the scheduler can
  start another carrier. Functions are compiled before it is known whether one is created, so each
  such call goes through two generated functions, which do nothing in a program without.
- **Continuations:** the multithreaded runtime has Scala Native's one-shot continuations unchanged,
  so virtual threads run (#1018); multi-shot ones and the single-threaded runtime stay without.
  A continuation may return on another stack and OS thread, so after each call of a continuation's
  C function, and at each entry from C, compiled code takes the thread's state again from C, which
  also moves the stack bounds to the stack that runs.
- **Margin of a continuation's stack:** 64 KB above its guard page, below the limit compiled code
  checks; its lowest quarter is the reserve for constructing a `StackOverflowError`, which compiled
  code never enters.

## Alternatives
- Thread-local variables in compiled code: too slow, see ADR 0028.
- The layout as a cargo feature: the compiler runs macros in the VM in-process, whose layout must not
  change.
- Yieldpoint traps (a protected page): a signal handler that redirects compiled code, beside the fault
  handler of ADR 0150.
- An own entry for threads C created that only registers them with the collector: every such
  thread would be `main` to monitors.
- Single-threaded by default with an opt-in flag: a program that starts a thread would fail unless
  built with the flag, unlike in Scala Native; the cost of the default for programs that start none
  stays within the agreed limits, with the exceptions below.
- No stack trace for `OutOfMemoryError`'s preallocated fallback while the runtime starts: saves
  ~80 µs and ~240 KB of `hello`, but traces of throwables built before `main` would differ from
  Scala Native's.
- Continuations that switch the pinned register and the stack bounds themselves: Scala Native's
  C files would change, and stop being the published ones.
- Taking the state again after every call of C: a call more for each, where only continuations
  switch stacks.
- One-shot continuations in the single-threaded runtime too: without OS threads only coroutines
  would use them, and that runtime goes after one release.
- Virtual threads that leave their carrier in module initialization, as in Scala Native:
  `module_load.c` keeps the construction in the carrier's thread-local state, and a wait outside
  the thread's continuation suspends to a boundary that does not enclose it, so the program
  crashes (`docs/upstream-bugs.md` 81, 82). The JVM pins a virtual thread in class
  initialization too.
- For the wait of a virtual thread: a fix of `waitForModuleInitializationMultithreaded` that treats
  a pinned virtual thread like a platform thread, upstream or as an overlay method, which would
  shadow `package object runtime` and rest on an unproven cause of the lost wake-up; or porting
  scala-native/scala-native#5417, which adds a field to `VirtualThread` and changes `module_load.c`.
- A margin of Scala Native's 48 KB room below its guard page, for its recursion depth exactly:
  the reserve would shrink to 12 KB, closer to guard pages that are 8 KB on Linux x86-64.

## Consequences
- Two CPU-bound threads take half the time of one:
  `just aot-src tests/aot-bench-threads parallel`.
- Limits agreed for programs that start no thread, against `--no-multithreading`: at most 5 % time
  and 1 MB memory. Measured on macOS arm64, three sessions, min / median, with
  `just aot-bench-build mt`, `just aot-bench-build st --no-multithreading` and
  `just aot-bench 20 st mt`:
  - `calls` −0.5 to 0 % / −0.2 to +0.1 %, `throwing` −3.4 to +2.3 % / +0.5 to +0.6 %.
  - `hello`: +0.3–0.4 ms on a 2.8–3.0 ms run (+10–13 %), a fixed cost: Scala Native's multithreaded
    bootstrap creates `MainThread` in the first module initialization, and
    `OutOfMemory.preallocateFallback` captures a stack trace.
  - `alloc` +6.6 to +7.7 % / +3.6 to +5.1 %, `loops` −18 to −21 %: code layout, not threads.
    Cranelift aligns no loop heads; a change of one instruction per poll moved `alloc` from +1 %
    to +7 % and `loops` from −7 % to −20 %.
  - Peak memory +0.74–0.86 MB, executables +0.91 MB.
- An extern that blocks but is not marked `@blocking` stalls collections, as in Scala Native.
- A virtual thread runs on a 1 MB stack and recurses 98 % as deep as in Scala Native
  (`virtualdepth`: 30 186 against 30 688 frames).
- A continuation's stack has only the two inaccessible pages of `delimcc_oneshot.c` below it (8 KB
  on Linux x86-64): a C frame larger than that near the limit could step over them; the margin
  and its reserve keep C code at least 16 KB above them.
- A virtual thread that waits for a module constructed elsewhere holds its carrier meanwhile, and
  is `RUNNABLE`, as on the JVM (Scala Native: `WAITING`).
