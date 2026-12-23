# ADR 0181 — The exhaustivity check warns only on matches it models

Status: accepted · Date: 2026-12-22

## Context
dotty warns that a match may not be exhaustive (E029) from its space engine (`SpaceEngine`), which
decomposes sealed types, expands case classes into their fields and, for GADTs, solves
constraints on each counterexample (`satisfiable`). A warning dotty does not give fails a
fatal-warning build that dotty passes; a missing one lets a build pass that dotty fails. #110 needs
both rare.

## Decision
- The typer runs the space engine after typing a match (`typer/exhaustivity/`), with dotty's
  `decompose`, `minus`, `isSubspace` and `display`.
- A match with a part the engine does not model is not checked: `unapplySeq` and irrefutable
  custom extractors, intersections, Java enums, sealed classes nested in classes, children whose
  type arguments do not follow from the selector's, types of a pattern's class not found below the
  pattern's type, selectors whose type parameters stand where
  they are not covariant (dotty's `shouldCheckExamples`), and matches past a step budget.

## Alternatives
- Refusing such matches under fatal warnings: refuses programs dotty compiles.
- Warning by an approximation: a false warning fails a build dotty passes.

## Consequences
- Some matches dotty warns about compile silently, e.g. a GADT match on `Expr[T]` and
  `List(...)` patterns.
