# ADR 0193 — Quoted local classes follow dotty 3.10: spliced members, clashes refused

Status: accepted · Date: 2026-12-23

## Context
A macro's quote may define a local class whose members mention the spliced type `V`
(`class Box { def f(a: V); def f(a: (Int, String)) }`). dotty 3.9's `PickledQuotes.spliceTypes`
copies such a class only if its parents or its block mention `V`; otherwise its members keep `V`,
bounded by the hole type, and erase to `Object` while their bodies use the spliced type. That is
unsound (scala/scala3#25245, `docs/upstream-bugs.md` 150: a `VerifyError`). 3.10 copies every class
whose members mention a spliced type (scala/scala3#26307), so the members get the spliced types;
two of them that then clash after erasure are refused with E120, as both versions refuse those of
a local class of a plain inline method. Ours spliced every member, as 3.10, but did not check the
classes of an expansion for clashes: the class failed at loading on the JVM and the VM called the
wrong overload (#1076, #1318).

## Decision
- Members of a quoted local class take the spliced types, as 3.10.
- The classes an inline expansion defines, macro results and nested expansions included, are
  checked for members that clash after erasure (E120, dotty's `ElimErasedValueType` check),
  reported at the outermost call.

## Alternatives
- Port 3.9: keep the pickled types of the members of a class 3.9 does not copy, for lowering only
  (a typing and a lowering view of a member's info). Sound in ours, but it ports behaviour dotty
  dropped as a bug, needs a second source of a member's signature, and differs from 3.10, which
  refuses the program 3.9 runs.

## Consequences
- A program whose quoted class has members that clash only after splicing is refused (E120),
  where 3.9.0 runs it: case 3.
- A member whose body uses `V` as the spliced type compiles and runs, as in 3.10, where 3.9.0
  refuses it (E007): case 3.
