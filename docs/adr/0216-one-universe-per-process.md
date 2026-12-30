# ADR 0216 — One universe per process, processes for parallel compilation

Status: accepted · Date: 2026-12-29 · Replaces: 0147 (universe forks)

## Context
ADR 0147 shared the universe's tables and maps behind an `Arc`, copied on write, so that stages of
a compiler run could work on forks of it, one thread each. No stage was moved onto forks: typing,
inlining and the macro VM take most of a run, and their state is not split from the universe.
Every run paid for the layer. File groups in processes (ADR 0158) came instead and compile real
projects.

## Decision
- **The universe is plain data**: vectors and hash maps it owns, neither shared nor `Send`; one
  thread uses it.
- **Parallel compilation of a unit is `--processes N`** (ADR 0158), a universe in each process.
- **Threads write the output files only**, each file's bytes made before (`typer::workers`); of
  several failures the first in file order is reported. Their number is `--threads N`, else
  `-Ybackend-parallelism N` as in dotty, else 1; under sbt `scivoloThreads`, default 4. The output
  is the same for any number (`just par-check`).

## Alternatives
- Keeping the forks for later: 8 to 11 % more instructions in every run (cats, circe, fs2, the Scala
  library, the Scala 3 compiler) and containers of our own in all code of the universe, for no user.
- Moving the stages onto forks: code generation and pickling are 23 % of a run, so 1.25× at best;
  typing needs its state split from the universe, many MRs.
- A universe behind locks: ids would depend on the schedule, and so the output.
- A copy of the universe per thread: the memory of processes, and the typer's state still to split.

## Consequences
- Four processes compile cats core, the Scala library and the Scala 3 compiler 1.9 to 2.1 times as
  fast as one, with 1.9 to 3.4 times the memory: each parses and indexes all files.
- The browser build and runs left to one process (ADR 0158) use one core.
