# ADR 0152 — Quirks: switchable compatibility for libraries relying on compiler internals

Status: accepted · Date: 2026-12-01

## Context
Some libraries rely on what a standard Scala compiler need not support. izumi-reflect 3.0.11,
under zio's `Tag`, `ZLayer` and `ZIO.service`, casts `Quotes`, `Symbol` and `TypeRepr` in its
macro to structural types and calls dotty's own members (`QuotesImpl.ctx`, `Symbol.denot`,
`SymDenotation.info`, `TypeRef.underlying`, `TypeLambda.typeParams`, `LambdaParam.paramVariance`)
through `Class.getMethod` and `Method.invoke` in `UncheckedNonOverloadedSelectable.applyDynamic`.
Our macros run in the VM on the overlay's quotes implementation, which has neither these classes
nor Java reflection, so the macro was refused (#500).

## Decision
- A quirk is a named, documented compatibility behaviour for such a library, on or off by
  default. `vm::quirks` is the one registry (`Quirk`, `Quirks`); each quirk has a module of its
  own there, with what it needs elsewhere named in that module's comment.
- Every compiler takes `--quirk NAME` and `--no-quirk NAME` (`lower::QuirkSwitches`): `scivolo`,
  `scivolo-aot`, `scivolo-jvm`, `scivolo-js`; the sbt plugin's bridge passes the scalac options
  `--quirk=NAME` and `--no-quirk=NAME` to them. An unknown name, or one both on and off, is an
  error. The quirks reach the macro VM through `macros::Settings`; script and executable caches
  are keyed by them.
- First quirk `izumi-reflect`, on by default: the VM's native of izumi's `applyDynamic` calls the
  overlay's `IzumiReflectQuirk.applyDynamic`, which answers exactly those members from the quotes
  implementation; any other member is refused, and `typeParams` of a type other than a type
  lambda or polymorphic type throws `NoSuchMethodException`, as dotty's has no such method
  without parameters. Off, the macro is refused as before.

## Alternatives
- Refuse izumi-reflect: zio's layers and services would not compile.
- General Java reflection in the VM (`Class.getMethod`, `Method.invoke`) over our quotes
  classes: it would expose our implementation's members under dotty's names to every library,
  not a few known calls of one.
- Patch izumi-reflect (a changed jar or upstream): it does not compile the published versions
  users depend on.

## Consequences
- A quirk is found by its name in `vm::quirks`, switched off by `--no-quirk`, and removed with
  its module and registry entry.
- A quirk's native replaces a library method by name and signature: a library version that
  changes them falls back to the refusal.
