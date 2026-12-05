# ADR 0155 — Lambda lifting moves to dotty's place in steps

Status: proposed

## Context
dotty lifts local functions and classes (`LambdaLift`) after `Constructors`; the lowering lifts
them before erasure, because its erasure types class members only. Side tables bridge the
distance to `Erasure`, `TailRec`, `Mixin`, `LazyVals` and `Constructors` (#588's spike). ADR 0010
asks for dotty's order.

## Decision
- The lift moves towards `Constructors` one phase group per MR, each behind the NIR oracle
  (`cargo test -p scivolo-lower --test oracle`) and the tree checker; the side table bridging the
  phases it passes goes in the same MR.
- Step 1: the lift runs directly before erasure, after `let_over_apply`.
- Step 2 ports `Erasure.typedDefDef` and `adaptClosure` for nested functions and lifts after
  `bridges`. If it does not reach the oracle's programs equal with less code than it removes, the
  lift stays before erasure and the difference is named as case 2 (same NIR).
- The steps after `bridges` (`tailrec`, local classes through `mixin` to `memoize`,
  `constructors`) are decided after step 2.

## Alternatives
- One move to `Constructors`: 65 of 276 programs refused or changed in the spike, with causes in
  five phases at once.
- Keeping the lift before erasure and naming the difference: the side tables stay, about 3k lines
  against dotty's 700.

## Consequences
- The phases between the old and the new place see local functions in their blocks, as in dotty.
- A lifted method owns the definitions in its body, as dotty's `changeOwnerAfter` leaves them.
