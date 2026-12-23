# ADR 0193 — Members of a quote's local class lower with their pickled types

Status: accepted · Date: 2026-12-23

## Context
dotty's `PickledQuotes.spliceTypes` replaces a quote's spliced types (`V` in `'{ ... }` of a macro
with `V: Type`) by a `TreeTypeMap` whose type map changes a class only in its parents. A local class
whose block mentions `V` nowhere but in members is not copied: its members keep `V`, an abstract
type bounded by the hole's type, and erase by it (`f(a: V)` to `f(Object)`). Its `ReTyper` does not
check the expansion against those members. Ours types the expansion with the spliced types and
checks it; with `V` the members' only type, the expansion did not type (#1076).

## Decision
- Reading a quote records, for each member of a class dotty does not copy and each parameter of
  such a method, its type with the spliced types abstract (`unpickle/pickled_members.rs`).
- Typing sees the spliced type, the views of lowering the pickled one (`Universe::set_pickled_info`);
  a copy of the class keeps it, a type lowering sets replaces it.

## Alternatives
- Typing with `V` abstract and dotty's `ReTyper` gap: refuses programs that run today, such as a
  member whose body returns a parameter of type `V` where the expansion needs the spliced type
  (dotty: E007); a check of expansions less.
- A second erasure of such members in the backend: two sources of a member's signature.

## Consequences
- A member whose body uses `V` as the spliced type compiles and runs where dotty refuses it (E007):
  case 2, the meaning is that of the expansion.
- The class files match dotty's: `f(Object)` beside `f(Tuple2)`; a class whose parents or block
  mention `V` has the spliced types, as dotty's copy.
