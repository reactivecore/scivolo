# ADR 0003 — Green threads in the VM

Status: accepted, implemented 2026-09-27 (`crates/vm/src/threads/`) · Date: 2026-09-25

## Context
The VM ran one thread and reported multithreading disabled, so Scala Native's concurrent tests
skipped, blocking sockets hung and waits with timeouts failed. Java threads can be mapped onto
OS threads, which requires a heap, caches and a callback table safe for concurrent use, or onto
green threads the VM schedules itself on one OS thread.

## Decision
Implement `java.lang.Thread` in the VM as green threads: the VM switches between interpreted
threads at calls, loop back-edges and blocking operations, on one OS thread. They also serve
as the implementation of Java virtual threads. OS threads are for native executables only
(ADR 0160); the interpreter stays on green threads.

Not taken: one OS thread per Java thread under a global lock, which needs the multithreaded
collector and a `Send` audit of the VM and still gives no parallelism; a non-recursive interpreter,
which still needs a coroutine where a thread parks below a Rust native or a C callback.

## Implementation choices (2026-09-27)
- Each green thread is a stackful coroutine (`corosensei`) with its own native stack and frame
  stack; the scheduler switches at parks, sleeps, monitor waits, `Thread.yield` and thread exit,
  and preempts by a tick counter at loop back-edges and calls (the runtime spin-waits).
- Externs marked `blocking` run on helper OS threads while the scheduler continues, their `errno`
  copied back; a program with one thread calls them inline. Sleeps, timed parks and waits are
  scheduler timers.
- The C runtime stays the single-threaded Immix build; its root scan covers every green thread's
  native and frame stacks (an addition to ADR 0004's patch).
- No lock word in the object header: monitors, `wait`/`notify` and `holdsLock` are a VM side
  table keyed by object address, and `MemoryLayout`'s offset accessors are overridden.
- Java virtual threads are reported unsupported (`isContinuationsSupported = false`) until they
  are built on green threads; Scala Native's `delimcc` continuations are not used.

## Consequences
- The VM stays single-threaded inside: no locks in the interpreter, heap or caches.
- A C call that blocks but is not marked `blocking` stops every green thread.
- Programs that need parallel speed-up get it only as native executables.
- Monitors, `LockSupport.park` and the `Thread` runtime hooks have to be implemented against the
  scheduler, with link-time multithreading reported as enabled; `MemoryLayout` and
  `Object.clone` see it disabled, as objects have no lock word.
