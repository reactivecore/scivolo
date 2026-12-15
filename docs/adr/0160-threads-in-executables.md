# ADR 0160 — Threads in executables

Status: proposed (the `throwing` median exceeds the 5 % limit) · Date: 2026-12-15

## Context
Executables were single-threaded (ADR 0028): `Thread.start` stopped the program, so they got no
parallel speed-up. Scala Native's C runtime has a multithreaded build: a lock word in each object,
a collector that stops every thread at safepoints, and `Thread`, monitors and module initialization
written for it. The interpreter stays on green threads (ADR 0003, #596).

## Decision
- **OS threads by default:** a `Thread` of an executable is an OS thread, as in Scala Native, whose
  `multithreading` setting defaults to true. `scivolo-aot --no-multithreading` builds the old
  single-threaded executable for one release; then it goes, and with it the single-threaded archive.
- **Thread state in the pinned register:** the exception slot, stack bounds and limit and the
  current `Thread` are one C `__thread` struct per thread; compiled code reaches it through
  Cranelift's pinned register (x21 on arm64, r15 on x86-64), set by every entry from C (ADR 0028).
- **Object header as a value:** `classes/header.rs` holds the offsets of both headers, one per build,
  checked against `ObjectHeader.h`; the macro VM in the same process keeps its one-word header.
- **Two runtime archives:** `libsnrt.a` and `libsnrt-mt.a` from the same C sources, the second with
  Scala Native's multithreading; the VM's shared library stays single-threaded.
- **Safepoints:** compiled code polls the collector's stop flag at the entry of a function that
  calls and before a backward jump, as Scala Native's code does without yieldpoint traps; the slow
  path is a function that keeps every register. A call of a `@blocking` extern runs unmanaged. A
  poll and a blocking call keep `errno`. The bracket relies on the collector's
  `scalanative_GC_set_mutator_thread_state` capturing the callee-saved registers before it changes
  any; a pointer-sized result waits in a frame slot until the thread is managed again.
- **Calls from C:** a function C calls runs in Scala Native's managed scope (its
  `externalThreads.c`, vendored), so a callback during a `@blocking` call or on a thread C created
  takes part in collections, and such a thread gets a `Thread` of its own.
- **Module initialization and memory order:** as Scala Native's multithreaded code generator:
  modules are constructed through its `module_load.c`, `@volatile` fields and ordered accesses are
  Cranelift's (sequentially consistent) atomics, final `@safePublish` fields are fenced.

## Alternatives
- Thread-local variables in compiled code: Cranelift's access calls a thunk that clobbers the
  caller-saved registers; call-heavy programs ran four times slower.
- The layout as a cargo feature: the compiler runs macros in the VM in-process, whose layout must not
  change.
- Yieldpoint traps (a protected page): a signal handler that redirects compiled code, beside the fault
  handler of ADR 0150.
- An own entry for threads C created that only registers them with the collector: every such
  thread would be `main` to monitors.
- Single-threaded by default with an opt-in flag: programs that start a thread fail, while the cost
  for those that do not is within the limits below.

## Consequences
- Limits agreed for single-threaded programs, against `--no-multithreading`: at most 5 % time and
  1 MB memory. Measured on macOS arm64 (`just aot-bench 20`, min / median, two sessions): `alloc` +2.7–3.4 % / +2.1–2.4 %,
  `calls` −0.5–+0.4 % / ±0, `loops` −5.5–−8.3 % / −5.2 %, `throwing` +4.8–4.9 % / +5.1–6.8 %,
  `hello` +0.3–0.4 ms on 2.4 ms; peak memory +0.76–0.91 MB, executables +0.95 MB.
- An extern that blocks but is not marked `@blocking` stalls collections, as in Scala Native.
- Virtual threads and continuations stay unsupported until #1018.
