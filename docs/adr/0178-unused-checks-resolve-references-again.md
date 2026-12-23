# ADR 0178 — Unused checks resolve references again, before and after inlining

Status: accepted · Date: 2026-12-22

## Context
`-Wunused:imports` (#110) needs to know which import selector each reference binds. dotty's
`CheckUnused` does not ask the typer: it walks the typed trees in three phases (after typing,
after inlining, after the pattern matcher) and resolves each reference again against the scopes
around it, by the precedence of definitions, named imports and wildcards. Marking selectors while
typing counts imports that typing only tried (a candidate extension a member wins, a trial of an
overload), and misses code the typer leaves out or expands later.

## Decision
- A component `CheckUnused` walks each typed file's trees as dotty's `CheckUnused` does and
  resolves each reference again (`resolveUsage`, `matchingSelector`, `resolveScoped`).
- It walks twice in `finish`: before inlining, registering the selectors to report, and after,
  resolving only, so the code of inline expansions and macros marks imports as in dotty's
  `PostInlining`; the warnings are of dotty's phase after the pattern matcher.
- Trees the typer drops but dotty's walk sees are kept as attachments: the tree a constant was
  folded from (`AdaptedTree`), the type class of a `derives` clause (`OriginalTypeClass`), the
  `CanEqual` instance found for a pattern or a comparison.
- The other `-Wunused` kinds (privates, locals, parameters, pattern variables, unset variables)
  use the same walk: the first walk registers the definitions and pattern variables, both walks
  record the symbols referenced (`refUsage`) and the variables assigned, as dotty's `RefInfos`.
- Where the typed trees differ from dotty's (desugared setters, refinement members without
  bodies, inline proxies, type variables of patterns), the check reports less, never more: a
  false warning fails a `-Werror` build dotty passes, a missing one is a `severity::low` bug.

## Alternatives
- Marking selectors when the typer finds a name through an import: simpler, but trial typings
  mark imports dotty reports, and it differs from dotty in each typing that is retried.
- Walking only once after inlining: imports inside inline methods would no longer be told apart
  from those of their expansions.
- Counting references while typing for the other kinds: same objection as for imports; the walk
  is there already.

## Consequences
- The `CanEqual` of a pattern is the instance the typer found, where dotty searches the scopes
  after the pattern matcher; both are the same where the instance is imported.
- A definition whose type is a `CanEqual` is never reported: `==` uses it without a tree.
