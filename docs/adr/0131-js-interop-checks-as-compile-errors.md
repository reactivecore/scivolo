# ADR 0131 — JS interop checks as a lowering phase that reports compile errors

Status: accepted · Date: 2026-11-24

## Context
dotty `-scalajs` checks JS interop in `PrepJSInterop`, a phase right after the typer
(`@js.native` on a class not extending `js.Any`, load spec annotations, `= js.native` bodies), and
`JSCodeGen` reports a few more errors (`js.native` outside a facade, the global scope as a value,
`isInstanceOf` of a JS trait). Both use `report.error`: compilation goes on and fails with all
errors. Our lowering and backends knew only refusals (`Unsupported`), which stop at the first one
and say "does not support", the wrong message for a program dotty rejects (#305).

## Decision
- The checks of `PrepJSInterop` run as the first lowering phase of `Backend::Js`
  (`lower::phases::prep_js_interop`), on the typed trees, as in dotty.
- `Lower::report_error` records an error with dotty's message; the phase and the Scala.js code
  generator use it where dotty calls `report.error` and carry on with dotty's placeholder tree
  (`undefined`, `erroneous`).
- A unit whose lowering recorded errors is refused with them as type errors, before any refusal
  of the lowering or a backend.

Alternatives: refusals with dotty's message (one error per run, framed as unsupported); the
checks in the typer (it has no backend setting and would run for every target).

## Consequences
- An error is placed at its definition, not at its annotation as dotty places it.
- Checks of later MRs (non-native JS classes, exports) go into the same phase.
