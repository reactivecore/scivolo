# ADR 0147 — Parallel compilation on universe forks

Status: accepted · Date: 2026-11-26

## Context
A compiler run types and generates all its source files as one unit on one thread (#281). On
the Scala 3 compiler (587 files) the typer takes 44 % of the run, lowering 21 %, JVM code
generation 12 % and pickling 11 %. Every stage writes to the one `Universe`, which fills and
memoizes lazily (462 of its 614 methods take `&mut self`), so no stage after indexing can run
on a second thread. Ids (`SymbolId`, `TypeId`, `TNodeId`) are given in creation order, and the
output must not depend on the schedule: class files, TASTy, warnings and refusals are the same
for any number of threads.

dotty runs code generation's post-processing on a pool (`-Ybackend-parallelism`, 1 to 16,
default 1) and waits for the results in submission order; neither scalac nor dotty types on
several threads.

## Decision
- **`Universe::fork`**: the universe after a sequential stage is frozen as a base behind an
  `Arc`; a fork owns what it adds (symbols, types and files with ids above the base's, shadowed
  infos, its memos) and is dropped after its task.
- **A task is one source file**, run on its own fork. Its output depends on the base and the
  file only, so it is the same for any thread count and schedule, without auditing the iteration
  orders of hash maps.
- **Merge in file order**: class files, TASTy and warnings in the order of the files; of several
  refusals or panics, the first in file order reaches the caller.
- **Threads**: `std::thread::scope` with a fixed number of workers that take the next file
  index from an atomic counter and keep their results until the merge; a named stack size; no
  locks around the universe.
- **One code path**: one thread runs the same tasks inline, one after the other; so does the
  browser build (`crates/web`).
- **Thread count**: `scivolo-jvm --threads N`, else dotty's `-Ybackend-parallelism N`, else 1 as
  dotty. Under sbt, which compiles independent subprojects at once, the plugin decides.
- Stages move onto forks one at a time, each with `just par-check` (output of 1, 2 and 8 threads
  compared byte by byte): code generation and pickling first, then lowering and typing.
- **Not taken:**
  - a clone of the universe per worker: memory times the workers, and the output depends on how
    the files are partitioned;
  - persistent maps in the universe: slower on one thread, where most runs stay;
  - locks around a shared universe: ids would depend on the schedule;
  - `fork(2)` per task: unsafe in a threaded process, and neither on Windows nor in the browser;
  - a fork per worker rather than per task: memos are reused, but identical output is only
    tested, not given by construction;
  - a class as the task: its trees and its companion's are made from one file;
  - rayon: its default pool is global state, a local pool adds two dependencies for 40 lines.

## Consequences
- A stage on forks recomputes per file the memos the base lacks; the stages before it must
  leave the base complete enough that a fork's additions stay small.
- Output identity holds by construction only for stages on forks; `just par-check` guards each.
- `--threads` beyond 1 changes nothing until a stage runs on forks, but for writing the class
  files of an output directory.
