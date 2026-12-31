# ADR 0215 — A computation on types is repeated after completing what it read

Status: accepted · Date: 2026-12-29

## Context
dotty completes a symbol whenever its info is read, also deep inside a comparison of types. Our
universe holds infos and parents without the typer, so a read before the completion gets a
placeholder: a class without parents, a type member without its alias. The answer then depended on
the order of the files (#1621).

## Decision
- The universe records each read of a placeholder: a member's info, or the base classes of a class
  a source defines that has no parents yet.
- The typer runs a comparison, a member lookup, the finding of a method's type, the avoidance of
  local definitions and the simplification of a tree's type while watching these reads. If there
  were any, it undoes the constraints, completes the symbols and runs the computation again,
  whether it succeeded or failed.
- A member lookup completes no methods and no member it finds: dotty's `findMember` gives them
  uncompleted, and completing them makes cyclic references, as of overloads without result types
  that call each other, or of `type R = A` beside `import R.*`.
- A question about types, as whether an expected type is a context function type, a class is
  erased, bounds conflict or a match is exhaustive, completes only the classes and type members it
  read: the inferred type of a value or method may need the definition being completed.
- The completion of a definition does not add its reads to the computation it interrupts.
- No memo keeps a result whose computation read a placeholder.
- A symbol already being completed stays a placeholder, as in dotty's cyclic references.

## Alternatives
- Completing from inside the universe: it would need the typer in each read.
- Completing all classes a type mentions before each comparison: more than dotty completes, so
  cyclic references dotty does not have, and the definitions reached only by the computation are
  still missed.
- Repeating only failed comparisons, as before: a comparison may succeed with a wrong bound, as
  `B >: DefTree` where `p.ThisTree` is `ValDef`.

## Consequences
- A direct call of `Universe::is_subtype`, `dealias` or `derives_from` in the typer is not
  repeated; where its types may reach a later file, it goes through `Typer::conforms`,
  `Typer::completing` or `Typer::completing_types`.
