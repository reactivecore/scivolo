# ADR 0151 — `CanEqual` searches: first success, in declaration order

Status: accepted · Date: 2026-12-01

## Context
dotty takes the first candidate that succeeds for a `CanEqual` search (`isCoherent` in `rank`)
and in exploration mode, without comparing it to the others. It tries the candidates in a
stable sort (deeper nesting level, then fewer parameters in the first clause, then owner with
more base classes) of the order `implicitMembers` gives. For an object with more than four
implicit names that order is a hash order over the offsets of dotty's name table, which move
with every name interned before: with `CanEqual[Vector[Int], R]` dotty takes `canEqualSeqs` or
`canEqualSeq` depending on unrelated code (scala/scala3#27660), and the inferred `R` differs.
The typer refused these searches when several candidates fit.

## Decision
- A search for `CanEqual` tries the candidates of a group in dotty's stable sort and takes the
  first success; a search nested in it ranks its candidates as any other.
- The implicit members of a class come in dotty's `computeMemberNames` order with the names of
  its parents first; among the members of one class, declaration order stands in for dotty's
  hash order. It equals dotty's order for up to four implicit names.
- Difference from dotty, case 3 (Upstream bugs to report, 54) and case 1: where dotty's choice
  among equal candidates depends on its name table, ours is the declaration order, which dotty
  gives for the program unchanged in its own one-file run of the #509 example.

## Alternatives
- Refuse when several candidates fit: refused 28 of 34 refused Ox test files and most ScalaTest
  `shouldBe` calls.
- Take the declaration order only where no value depends on the choice (no `ClassTag` or other
  argument of the inferred type): the check is costly and still refuses programs dotty compiles.
- Reproduce dotty's hash order: it depends on every name dotty interned before, in its own
  order of reading sources and TASTy files; not reproducible.
