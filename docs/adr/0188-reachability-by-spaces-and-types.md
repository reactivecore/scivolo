# ADR 0188 — The reachability check decides by spaces and by types, the stronger verdict wins

Status: accepted · Date: 2026-12-23

## Context
dotty warns that a case is unreachable (E030) or reachable only by `null` (E121) from the spaces
of its exhaustivity engine (`SpaceEngine.checkReachability`): a case is unreachable when what it
matches of the selector (`intersect`) is a subspace of what the earlier cases match. Our check
compared types and extractor patterns of the same `unapply` only, so it missed cases that several
earlier cases cover together, e.g. `case Some(_)` after `case Some(true)` and `case Some(false)`.
The space engine of ADR 0181 refuses parts it does not model; the type check models some of them,
e.g. custom extractors with any result and arrays of different element types.

## Decision
- Each case gets two verdicts: one from the spaces of `typer/exhaustivity/` (with dotty's
  `intersect`), one from the type check. The stronger wins: unreachable, then reachable only by
  `null`, then deferred (the case and the earlier ones match nothing), then reachable.
- A case the spaces refuse gets the type check's verdict alone. An earlier case the spaces refuse
  is left out of their earlier cases, which can only make a case look reachable.
- The spaces of the reachability check keep the reference of an extractor's `unapply` and refuse
  one of an extension or an unstable prefix (dotty's `isSameUnapply`); `null` is a value of its
  own constant type (dotty's `isSubType` of `null`).

## Alternatives
- Spaces only: loses the warnings the type check gives where the spaces refuse.
- Types only: misses the warnings of cases several earlier cases cover.

## Consequences
- A wrong verdict of either check is a false warning; both follow dotty's rules, and a shape
  neither models stays unchecked (ADR 0181).
- The type check can go once the spaces model what it covers.
