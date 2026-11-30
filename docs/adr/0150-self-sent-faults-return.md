# ADR 0150 — Scala Native's fault handler, without stack guards

Status: accepted · Date: 2026-11-30

## Context
Scala Native's runtime installs a SIGSEGV handler (on macOS also SIGBUS) at start. It returns on
a signal the process sent itself (`kill`, `raise`, `sigqueue`, `tgkill`: `si_code` `SI_USER`,
`SI_QUEUE`, `SI_TKILL` with its own pid; Scala Native #4805). Any other fault outside its stack
guards goes to the handler installed before, else it prints `Unhandled signal N, si_addr=P` and
a stack trace and calls `_exit(N)`. Its 0.5.13 suite tests `raise(SIGSEGV)` returning 0 on
Linux. The VM had no such handler: Rust's stack overflow handler took the fault, reset the
default action and returned, so a program's second `raise(SIGSEGV)`, or a fault in C code, ended
the VM by the signal instead. A handler needs its previous action outside `Vm`: the signal
reaches a process, not a VM.

## Decision
- `natives/ffi/faults.rs` installs the handler once per process, when `runtime.init` calls
  `StackOverflowGuards.setup` or a snapshot is restored, and keeps the previous action of each
  signal in a process-wide `OnceLock`, written once and only read after.
- A self-sent fault returns. Any other fault goes to the previous handler, Rust's stack overflow
  report, first; when that returns, the handler prints Scala Native's `Unhandled signal` line
  without a stack trace and calls `_exit(sig)`.
- The handler does not port Scala Native's stack guard pages: the VM checks its stack itself.

## Alternatives
- No handler, the test a known failure in `scripts/sn-report.sh`: a program that sends itself
  SIGSEGV twice ends, where Scala Native's returns.
- The `Unhandled signal` exit in place of the previous handler: it would hide Rust's stack
  overflow report of the VM's own thread stacks.
- The default action after the previous handler: a fault ends the VM by the signal, where Scala
  Native's program exits with status N.

## Consequences
- The previous actions are the only state outside `Vm` besides the callback slots, the
  collector and the SIGINT counter.
- On macOS `raise` and `kill` give no `SI_USER`, so a fault is never self-sent there, as in
  Scala Native: the first `raise(SIGSEGV)` exits with status 11.
- A fault in the VM itself, not only in a program's C code, exits with status N and no core
  dump.
