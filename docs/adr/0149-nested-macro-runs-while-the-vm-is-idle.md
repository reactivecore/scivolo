# ADR 0149 — Macro calls in an implementation read from TASTy run while the VM is idle

Status: accepted · Date: 2026-11-28 · Amends ADR 0130

## Context
TASTy holds macro calls and macro annotations unexpanded; a macro implementation lowered from
it (ADR 0130) may reach one, e.g. a given made by `derives` with an inline macro `derived`.
dotty runs class files, where it is expanded. The file is lowered on a class miss, inside the
running macro: the VM cannot be re-entered there, and a process has one VM (ADR 0004).

## Decision
- **Deferred**: a file with a macro call or macro annotation, lowered on a class miss, is not
  served; the provider records it as deferred, its classes stay missing.
- **Idle**: when the run that missed it ends, the driver lowers each deferred file with the VM
  as its macro runner, supplies the NIR (or the refusal) to the provider and its cache, forgets
  the VM's missed names, and runs the outer macro again. A module whose construction failed in
  the run before is constructed again on its next access. A supplied file is never deferred
  again, so the outer macro runs at most once more per deferred file.
- **Nesting**: an inner macro's deferred files are handled the same way, inside the lowering of
  the outer file. The files being lowered form a stack; a file already on it, or beyond
  `MAX_NESTED_MACRO_FILES` (32), is left deferred, so the run that missed it fails as a missing
  class.
- **Failures**: an inner macro call that fails or is refused becomes a throw of "a macro call
  in a macro implementation read from TASTy: <why>" (ADR 0130's rule), so only an expansion
  reaching it is refused; a failing inner macro annotation refuses the file.
- **Implicit searches** of an inner expansion run in the context of its call rebuilt from the
  TASTy trees around it as the typer of its source had it: package clauses, class bodies,
  imports, block definitions, method parameters, case bindings, and for a call in an `Inlined`
  tree the context of that tree's call. Calls in a class's parents or constructors have none:
  a search there is refused.
- **Positions** of an inner expansion are in the file's stand-in source (path and lines).

## Alternatives
- A second VM for inner runs: rejected, one collector per process (ADR 0004).
- Re-entering the VM at the class miss: rejected, class loading has no access to the VM and
  the outer host is installed.
- Lowering the static closure of the implementation before the run: rejected in ADR 0130.
- Typer-inlining only, no inner run: rejected, the inner call is a macro; its result needs
  the implementation run.
- Serving the file with throws and replacing the class when one is reached: rejected, the VM
  cannot replace a loaded class.

## Consequences
- The outer macro runs once more per round of deferred files; a macro with side effects
  shows them once per run.
- A file with macro calls no expansion reaches is now expanded too (ScalaTest's `Assertions`),
  once per cache entry.
- An inner macro that reads its call's source text is refused.
