# ADR 0156 — A macro's run parks in its implicit searches

Status: proposed · Date: 2026-12-05 · Replaces ADR 0037

## Context
`Expr.summon` and `Implicits.search` need the typer's implicit search while the macro runs. The
typer has lent its tables to the expansion and the macro's host is a `'static` trait object the
VM holds (ADR 0029), so the host cannot call back into the typer. ADR 0037 answered each search
between runs: the expansion ran again from its start with the answers so far, `n + 1` runs for
`n` searches, at most 64; side effects happened once per run and the work grew with the square
of the searches. dotty runs the macro once and has no limit.

## Decision
- **Park**: a search no answer covers parks the expansion's main green thread (`Wait::Macro`,
  woken by nothing else) and ends the VM's run; the host goes back to the runner, which hands
  the tables back and returns `MacroError::Search` with the run's handle (`ParkedRun`, the
  expansion's number). The typer answers the search, possibly running other macros meanwhile,
  and calls the expansion again with the answer and the handle; the runner lends the tables
  again and resumes the thread, whose `reflect` native asks the host again.
- **Children**: `Symbol.children` of a sealed class without TASTy is a question of the same kind
  (`Question::Children`): the typer completes the classes beside it as dotty's `children` does,
  also while the unit is typed. A macro annotation reads the typed classes instead.
- **Definitions**: a transparent macro that reads a definition of the run still to be typed asks
  the typer to complete it (`Question::Complete`), as dotty's completers do on demand. The host
  asks before it reads, never answers from what it knows of a pending definition.
- **Overloaded calls**: `Select.overloaded` asks the typer which alternative applies
  (`Question::Overloaded`), as dotty's calls `resolveOverloaded`. The question and its answer hold
  types and symbols, no trees, so that a rerun asks the same one; the host builds the call. The
  single abstract method type a function value gets as an argument is another (`Question::Sam`).
- **State**: what belongs to one expansion (arguments, number, unsupported feature, failed
  modules, result cell) is one `Expansion`, moved into the parked run and back, so a nested
  expansion does not overwrite it. The parked runs form a stack, innermost last.
- **Give up**: when the typer refuses an answer, it calls the expansion with `abandon`; the run,
  and runs still parked inside it, resume with `VmError::Cancelled`, which unwinds without
  `catch` or `finally`, and the expansion is refused.
- **Reruns stay** where a thread cannot park: the browser build (no coroutines) and searches off
  the macro's main thread. There a search refuses the run, the expansion runs again with the
  answers, at most 64 times (`MAX_SEARCHES`), as dotty's deterministic macro asks the same
  searches in the same order.
- **Macro annotations** park and rerun as other macros do; one that searches for an implicit stays
  refused, as the typer has no context of a call for it.
- **ADR 0149**: a run that parked returns from the driver before its round of deferred files;
  the round follows when the run ends, and the expansion then runs again from its start.

## Alternatives
- Keep the reruns (ADR 0037): rejected, `n + 1` runs, side effects per run, a limit dotty lacks.
- Lend the typer to the host as a callback: rejected, the host is `'static`; it needs `unsafe`
  or `Rc<RefCell<_>>` over the typer.
- A ranking of overloads in the host: rejected, a second, smaller copy of the typer's rules that
  refuses or gets wrong what it lacks.
- A raised limit only: rejected, it keeps the quadratic work and the repeated side effects.

## Consequences
- An expansion runs once; 400 searches take 0.6 s of CPU instead of about 12 s.
- The collector scans a parked thread's frames as any suspended thread's.
- Each parked run keeps its main stack's address space reserved until it ends.
- Threads a parked macro started keep running in the scheduler of a nested expansion.
- Two paths: the browser build and searches off the main thread rerun.
