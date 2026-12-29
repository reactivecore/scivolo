# ADR 0025 — One ranking of implicit candidates, each tried once in dotty's order

Status: accepted · Date: 2026-10-14 · Revised: 2026-12-29 (the search ranks as dotty's `rank`
instead of trying all candidates and refusing where the order matters)

## Context
Dotty ranks the candidates for a value, a conversion and an extension method by one method, `rank`
(`Implicits.scala`): it tries them one by one in the order of `compareEligibles`, each once, drops
those that rank below the best success, and after an ambiguity goes on only with those that rank
above it. A candidate it does not try reports nothing and fails nothing. Our search tried every
candidate of a level, ranked the successes afterwards, by a method of its own for each of the
three kinds, and typed the winner again.

## Decision
- **One ranking:** `rank.rs` ports `rank`, `disambiguate` and `healAmbiguous`; a search gives it how
  one candidate is tried (`Ranking`).
- **Tried once:** the state after a success is set aside while the next one is tried, and
  resumed if it wins, so the winner is not typed again.
- **Equal in dotty's order:** candidates `compareEligibles` leaves equal are tried in dotty's
  order, as the winner may depend on it where the comparison is not transitive: those of a block
  or a parameter list the last defined first, imported names as the import lists them, the members
  of a class by declaration. Only for a class of more than four implicit names does dotty take the
  order from its name table (ADR 0151, case 1).
- **Undecided comparisons:** a pair whose comparison we do not model (a type constructor whose
  parameter variances are unknown) refuses the search if the outcome depends on it.

## Alternatives
- Rank all successes afterwards and refuse where dotty's order decides (until 2026-12-29): refused
  programs dotty compiles, and took a winner where a candidate dotty tries first is ambiguous.
- Undo each success and type the winner again: twice the work, and a second typing gives other fresh
  names and by-name implicits.

## Consequences
- What only a refused candidate dotty would not try needs no longer refuses the search.
- A nested search that fails inside a candidate decides the outer one as in dotty: ambiguous and
  underspecified ones stop it unless a better candidate succeeds.
