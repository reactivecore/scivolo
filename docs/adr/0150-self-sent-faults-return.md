# ADR 0150 — A fault the process sends itself returns

Status: proposed · Date: 2026-11-30

## Context
Scala Native's runtime installs a SIGSEGV handler (on macOS also SIGBUS) at start; it returns on
a signal the process sent itself (`kill`, `raise`, `sigqueue`, `tgkill`: `si_code` `SI_USER`,
`SI_QUEUE`, `SI_TKILL` with its own pid; Scala Native #4805) and passes any other fault on.
Its 0.5.13 suite tests `raise(SIGSEGV)` returning 0 on Linux, also on a second thread. The VM
had no such handler: Rust's stack overflow handler took the first such signal and reset the
default action, so the second one ended the process. A handler needs its previous action
outside `Vm`: the signal reaches a process, not a VM.

## Decision
- `natives/ffi/faults.rs` installs the handler once per process, when `runtime.init` calls
  `StackOverflowGuards.setup` or a snapshot is restored, and keeps the previous action of each
  signal in a process-wide `OnceLock`, written once and only read after.
- A self-sent fault returns. Any other fault goes to the previous handler (Rust's stack overflow
  report) if one was installed, else the default action is restored and the fault ends the
  process, as before.
- The handler does not port Scala Native's stack guard pages: the VM checks its stack itself.

## Alternatives
- No handler, the test a known failure in `scripts/sn-report.sh` (until now): a program that
  sends itself SIGSEGV twice ends, where Scala Native's returns.
- Scala Native's last resort, printing `Unhandled signal` and `_exit(sig)`, in place of the
  previous handler: it would hide Rust's stack overflow report.

## Consequences
- The previous actions are the only state outside `Vm` besides the callback slots, the
  collector and the SIGINT counter.
- On macOS `raise` gives no `SI_USER`, so the fault is not self-sent there, as in Scala Native.
