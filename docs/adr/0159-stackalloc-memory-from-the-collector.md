# ADR 0159 — `stackalloc` memory of executables from the collector

Status: accepted · Date: 2026-12-14

## Context
Scala Native compiles `stackalloc` to LLVM's `alloca`. Cranelift has fixed frame slots only. A
`stackalloc` with a dynamic count, or one that runs again while its earlier memory is in use, needs
other memory, scanned by the collector and released at some point.

## Decision
- A `stackalloc` of a constant count that lies on no cycle of the control flow graph is a fixed slot
  of the frame.
- Every other one takes a new conservatively scanned array (`BlobArray`) from the collector each
  time it runs. A slot of the frame holds the newest array's address.
- The collector decides how long an array lives: while anything it scans points into it, such as the
  stack, an object's `Ptr` field or other `stackalloc` memory. An array has one spare byte, so a
  pointer to the end of the memory counts.

## Alternatives
- An escape analysis that reuses the memory of a loop, as Scala Native's (`TrackStackallocEscape`):
  Scala Native's reuses memory still in use (`docs/upstream-bugs.md` 78). One that follows every
  pointer keeps too much, e.g. in a loop whose state is computed from the buffer, or is large.
- Arrays linked to the previous one until the function returns: a loop grows without bound.
- A shadow stack per OS thread: wrong for virtual threads, which interleave on one thread; one per
  virtual thread needs code in the stack switch and at every exit of a function.
- `malloc`, freed at every exit: each block has to be registered as a root, and an abandoned virtual
  thread leaks its blocks.

## Consequences
- A pointer to the memory of an earlier iteration, or of a function that returned, stays valid while
  the collector sees it.
- The memory of an earlier iteration to which only C memory points, or only a number in an object, is
  reclaimed.
- A fixed `stackalloc` in a loop allocates and can start a collection; large ones cost the most.
- A large `stackalloc` does not overflow the stack; one of 2 GB or more stops the program.
