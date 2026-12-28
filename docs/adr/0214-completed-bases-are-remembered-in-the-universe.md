# ADR 0214 — The universe remembers the classes whose base classes are completed

Status: accepted · Date: 2026-12-27

## Context
Before a member lookup the typer completes the classes a class derives from (`complete_bases`).
The walk over the linearization and the prefixes of its parents ran on each lookup, also when
nothing was left to complete.

## Decision
- The universe holds the set of classes with completed bases, beside its linearizations.
- A class enters it only when the walk finds no class pending or being completed, no parent
  prefix unresolved and no Java signature left to complete.
- The set is emptied with the linearizations (a class gets parents, a type member another info),
  and when a package's declarations change, as a parent `Fac.Delegate` may then name another `Fac`.
- A debug build repeats the walk on each hit and asserts that it finds nothing.

## Alternatives
- A set in the typer: it does not see the changes of parents and declarations, which the universe
  gets from several callers.
- A flag in each symbol: clearing it means visiting all symbols.
- An index of the classes each class depends on: exact, but more state than the few clearings cost.

## Consequences
- Whatever changes base classes goes through `set_parents`, `set_info`, `define` or
  `decls_changed`; a new way must empty the set too.
- A fork of the universe (ADR 0147) clones the set with the linearizations.
