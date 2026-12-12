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
- **`Universe::fork`**: the universe after a sequential stage is the base its forks share; a
  fork owns what it adds (symbols, types and files with ids above the base's, shadowed
  infos, its memos) and is dropped after its task.
- **Tables copied on write**: the universe's tables (symbols, types, names, lists) are plain
  tables behind an `Arc`, ids from 0, written in place while no fork holds them. A fork shares
  them; what it adds goes to a table of its own with ids from the shared count on, and its first
  change to a shared entry copies that table. The base, too, adds beside its live forks and
  copies on a change; once they are dropped it writes in place again. A read without forks
  pays one `Arc` deref and a test for the added entries.
- **Maps shadowed**: the universe's maps (by symbol, by tree, memos) share their base the same
  way; a fork's sets and removals go to a map of its own that shadows the base's keys, and a
  change of a base value copies that value only. A fork's library files get ids above the base's.
- **Readers shared**: the jars and the JDK's class files are read through one reader each,
  behind a lock; what they read gives no id, so the schedule cannot reach the output.
- **Cost accepted**: on one thread with no fork the Scala 3 compiler compiles 2.7 % slower
  (2.4 % more instructions) than with plain tables. The simplest algorithm is kept for that
  cost (decision of 2026-11-27); the variants below that cost less are more code.
- **A task is one source file**, run on its own fork. Its output depends on the base and the
  file only, so it is the same for any thread count and schedule, without auditing the iteration
  orders of hash maps.
- **Merge in file order**: class files, TASTy and warnings in the order of the files; of several
  refusals or panics, the first in file order reaches the caller.
- **Threads**: a fixed number of scoped worker threads per stage, no thread pool kept between
  stages, no locks around the universe.
- **One code path**: one thread runs the same tasks inline, one after the other; so does the
  browser build (`crates/web`).
- **Thread count**: `scivolo-jvm` and `scivolo-js --threads N`, else dotty's
  `-Ybackend-parallelism N`, else 1 as dotty. Under sbt, which compiles independent subprojects at
  once, the plugin's `scivoloThreads` decides, default 4. `scivolo-aot --threads N` bounds its
  Cranelift workers, else one per core.
- Stages move onto forks one at a time, each with `just par-check` (output of 1, 2 and 8 threads
  compared byte by byte): code generation and pickling first, then lowering and typing.
- **Not taken:**
  - a clone of the universe per worker: memory times the workers, and the output depends on how
    the files are partitioned;
  - persistent maps in the universe: slower on one thread, where most runs stay;
  - tables in layers everywhere, a fork's layer on frozen ones, also in the base: every read
    finds its layer first, and the Scala 3 compiler compiled 3.8 % slower (5.3 % more
    instructions) on one thread with no fork;
  - a full copy of the tables per fork: about one universe of memory and 0.1–1 s per fork;
  - the base inline rather than behind an `Arc`, with its own copy for forks: 0.6 G fewer
    instructions than the accepted tables (371.8 G against 372.4 G), for a second copy path;
  - the symbols as a plain `Vec`, not shared: about 5 G fewer instructions, but each fork
    needs a copy of all symbols;
  - locks around a shared universe: ids would depend on the schedule;
  - a jar reader and a JDK per fork: each task reopens the jars, reads their directories again
    and decodes again the JDK classes the base decoded;
  - every class file read before the first fork: memory and start-up time for classes most runs
    never look up;
  - `fork(2)` per task: unsafe in a threaded process, and neither on Windows nor in the browser;
  - a fork per worker rather than per task: memos are reused, but identical output is only
    tested, not given by construction;
  - a class as the task: its trees and its companion's are made from one file;
  - rayon: its default pool is global state, a local pool adds two dependencies for 40 lines.

## Consequences
- A stage on forks recomputes per file the memos the base lacks; the stages before it must
  leave the base complete enough that a fork's additions stay small.
- Of the accepted cost, about 5 G instructions go to the `Arc` deref and 4–7 G to the test for
  the added entries, at about 1.8 G reads each of a symbol or type per run.
- A fork that changes a symbol of the base copies the whole symbol table; a stage whose forks do
  so needs a finer copy (by chunk or by symbol) if the copy shows in its measurement.
- Output identity holds by construction only for stages on forks; `just par-check` guards each.
- A task runs on a worker's stack with more threads and on the caller's with one, so a stage
  moved onto forks needs the same stack depth on both.
