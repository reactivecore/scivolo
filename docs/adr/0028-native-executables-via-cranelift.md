# ADR 0028 — Native executables via Cranelift, exceptions as flags

Status: accepted · Date: 2026-10-15

## Context
Scripts should also build as native executables (#113). Scala Native's own toolchain
(Reach, Interflow, LLVM, clang) takes 3.4–5.6 s for hello world. Compared with a
spike (#113): Cranelift compiles the whole library in 6.5 s on one core from pure
Rust crates; LLVM makes the best code but is a version-pinned library of hundreds of MB; QBE, MIR
and libgccjit are C libraries without Cranelift's arm64 Mach-O writer and ABI coverage.

## Decision
- **Backend:** Cranelift (`cranelift-codegen`, `-frontend`, `-module`, `-object`) in the crate
  `crates/aot`, binary `scivolo-aot`; NIR is translated to CLIF directly, one object file per
  build, linked with `cc` against `libsnrt.a`, the static archive of `native/`.
- **Exceptions:** a flag slot in the thread's state checked after every call, jumping to the
  handler or returning to the caller, as the VM's `Result` unwinding does. No Itanium tables:
  Cranelift writes none on Mach-O, and `try_call` leaves unwinding to the embedder.
- **Thread state:** the exception slot and the stack limit are words of one struct, whose address
  Cranelift's pinned register holds while compiled code runs. The register is callee-saved in C;
  each function C calls is compiled behind an entry that sets it and restores C's value.
  Thread-local variables in compiled code made call-heavy programs four times slower (#596).
- **GC:** Immix scans stacks conservatively; no stack maps.
- **Threads:** executables are single-threaded: the link-time property and the `LinktimeInfo`
  accessor `isMultithreadingEnabled` are both false, so objects have no lock word and
  `Thread.start` is refused. `--multithreading` (hidden, in progress, #596) makes both true: objects
  have a lock word, the thread's state is thread-local, and the executable links `libsnrt-mt.a`, the
  same C sources with Scala Native's multithreading. A build has one header or the other, so that
  while the flag is off by default, programs without threads pay no lock word.
- **Safepoints (with `--multithreading`):** compiled code polls the collector's stop flag, as Scala
  Native's code does without yieldpoint traps: at the entry of a function that calls and before a
  backward jump, the slow path in a function that keeps every register. A trap page would need a
  signal handler that redirects compiled code. A call of a `@blocking` extern runs unmanaged, so
  collections do not wait for it. A poll and a blocking call keep `errno`. The bracket relies on
  the collector's `scalanative_GC_set_mutator_thread_state` capturing the callee-saved registers
  before it changes any; a pointer-sized result waits in a frame slot until the thread is managed
  again.
- **Calls from C (with `--multithreading`):** a function C calls runs in Scala Native's managed
  scope (its `externalThreads.c`, vendored), so a callback during a `@blocking` call or on a thread
  C created takes part in collections, and such a thread gets a `Thread` of its own. An own entry
  that only registers the thread was rejected: every such thread would be `main` to monitors. The
  state of a thread other than main is a root through a list the collector scans; a thread-exit
  destructor removes its entry by address without reading thread-local memory, which the C
  library may have freed by then.

## Consequences
- Codegen takes microseconds per function; the external link dominates the build time.
- Every call costs a load and a branch for the flag; zero-cost exceptions would need our own
  `.eh_frame`/LSDA writer.
- No variadic calls or struct values in Cranelift's calls: C shims cover them.
