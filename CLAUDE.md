# scala_interpreter — project rules

Research project: a fast Scala 3 (3.9) interpreter for scripting, in Rust.
Research goes as a comment on its GitLab issue, throwaway experiments in `spikes/`, the
plan in the open GitLab issues. The four goals, in order of precedence when they
conflict: robustness > extensibility (the code can be extended easily) >
conciseness > performance. All four matter; performance comes last in a
conflict but is still a main goal.

Rust style follows rcui (`gitlab.rcxt.de/nos/rcui`, its `CLAUDE.md` is the
reference); the rules below are the ones that carry over.

## Differences from dotty

Behave as dotty and Scala Native do. A difference is accepted only when:

1. it is hard to avoid and does not matter, e.g. an order dotty takes from a hash table;
2. ours is provably better and semantically equivalent, e.g. faster or shorter generated code;
3. dotty has a bug, listed in `docs/upstream-bugs.md`.

The MR names each such difference and which case it is.

A compile error may have another message than dotty's when it says the same and helps as much,
also where a program sees it (`typeCheckErrors`); we use dotty's text where we can, but need not.
It should have dotty's error code (`E008` …); another code that makes sense is a `severity::low`
bug. User code that breaks on such a message or code gets its own ticket, with the severity of
the breakage. A warning follows the same rule, and a build with fatal warnings that passes with us
and fails with dotty, or the reverse, is a `severity::medium` bug, unless our extra warning is
correct. Scivolo is a Scala compiler of its own: it may give warnings dotty lacks, also new ones
of its own, and may implement more than dotty; a correct warning that dotty does not give is no
bug, a false one is.

An example in an issue, MR, comment or doc is self-complete: pasted unchanged into a file, it
shows the claim, so it has every definition, import and compiler flag it needs. It states what
dotty and we do with it, as run, not as remembered.

A bug, ours or upstream, in an issue or in `docs/upstream-bugs.md`, is
always described by how to reproduce it (a self-complete program or a named test, with the
command), the expected behaviour and the observed behaviour. An entry of `docs/upstream-bugs.md`
also says, as run, whether the upstream bug reproduces and whether scivolo has it.

The main goal is the same meaning as dotty: runtime behaviour, casts and erasure, soundness.
Equal typed trees are the evidence for it, not the goal. A difference that changes meaning is
never case 1 or 2, and a refusal is better than a wrong result.

## Research methods

To find out how dotty does something, use these sources rather than guessing:

1. **Sources**: `ref/scala3` (3.9.0); find the method whose decision gives dotty's output.
2. **Dotty internals at runtime**: when reading leaves it open, trace dotty. First its flags
   (`-Xprint:PHASE`, `-Ydebug`), then debug printing: copy the dotty files to change into
   `tmp/dotty-debug/src`, switch printers in `config/Printers.scala` (`gadts`, `constr`,
   `inlining`, `implicits`, `typr`) to `default` or add `println`s, and compile them with
   scala-cli against the published `scala3-compiler` jar, whose classes they shadow
   (`ref/scala3` has no sbt build). Write which call chain decides, with excerpts, on the issue.
3. **Development history**: the PR that added the test or method, its issue, review
   discussion and follow-up issues (`api.github.com/repos/scala/scala3/...` via WebFetch).
   They tell what was intended and whether the behaviour is known to be buggy.
4. **Papers**: the papers behind a feature (e.g. GADTs: SCALA 2019 and 2021, OOPSLA 2022
   "A case for DOT") give its model and the sound answer.

A dotty bug (case 3) needs evidence: a program dotty accepts that fails at runtime, or a
contradiction with the spec or a paper, or an upstream report. Unusual output alone is not a
bug; copy it. Check claimed equivalence by running: our VM against the JVM, `just nir-cmp`,
`just jvm-check`.

## Build / test / lint

Once a workspace exists, every command lives in a `Justfile`; `just gates`
(fmt + clippy with `-D warnings` + test) must pass before every commit.
Spikes are exempt from the gates but still formatted with `rustfmt.toml`.

Tests stay proportionate to the code they cover: no stub tools, fake
environments or test harnesses for a few lines of glue. A small fix or
script may go without a test.

A fixed bug, also one a reviewer finds, gets a regression test that fails without the fix and
runs in CI (`just ci`); probes in tmp/ and the dotty suite reports do not count.

## Comments

Minimal. State only what code does, never why — no rationale, history,
alternatives, or reviewer notes. Every `unsafe` block carries a concise
`// SAFETY:` justification (mandatory). A module comment (`//!`) only where
the file name and items do not already say what it holds, a line or two.
Public items carry a doc comment that starts with a verb ("Determines the last accessor
of a type"), not the result ("Last accessor of a type"); getter-like items may name it.
A `pub` fn of 30+ lines or several cases also names its inputs, cases, effects, refusals
and the dotty / Scala Native method it ports, in a Scala developer's words: cases by the
Scala code they handle, refusals by the programs not supported, no restated code (gaps:
`just doc-gaps`). The more an item is used, the more it is documented.
Rationale goes in `docs/adr/`, one decision per file. An ADR records a decision with its
alternatives, not implementation details; an MR that changes an ADR also scans the others for
ones no longer needed. A file with translated code starts with its license notice, which lists
its upstream files:

```rust
// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/parsing/Scanners.scala
```

## Code style

- No source file over 200 lines, tests excluded; split by what the code is
  for, not by size. Exempt: a data table or a set of type definitions (e.g.
  the TASTy tag table). An API (a type's or trait's public methods, or a set
  of API-like helpers) may have up to 400 lines where one file reads better
  than a split. A file that ports
  exactly one dotty method or one dotty phase may have up to 300 lines. The
  license notice does not count.
- Group by meaning, not by syntactic form: no `types.rs`, `enums.rs`,
  `utils.rs`. A type lives beside the code that uses it.
- The reader is a Rust developer; use the shorter idiom where the language
  has one (`let … else`, `?`, iterator adapters).
- An item is `pub` or private; modules hide it. Only `mod` declarations and
  `macro_rules!` re-exports carry `pub(crate)`/`pub(super)`.
- No `Rc<RefCell<_>>` in runtime state, no global state, no async, no macros
  that obscure control flow, minimal generics. Arena / index handles over
  pointers. In the VM, `unsafe` lives only in `heap.rs` (every raw memory
  access by address goes through `heap::read`/`heap::write`), `stack/` (frame
  stacks and green-thread coroutines), and `natives/ffi/` and
  `natives/callback.rs` (the C boundary); outside it, only in
  `crates/libimage/src/image.rs` (maps the library image) and `crates/web/src/lib.rs` (the
  browser module's exported ABI, ADR 0127). The callback
  slot table (ADR 0002), the collector (ADR 0004), the SIGINT counter
  (ADR 0013) and the fault handler's previous actions (ADR 0150) are the only state outside
  `Vm`; in `crates/web`, its one session (ADR 0127).
- A bounded computation with its own state is a component (ADR 0113): a struct
  that owns that state, created, run with its services (`&mut Typer`,
  `&mut Universe`) as arguments, and dropped; its helpers are its methods or
  free functions, not `impl Typer` methods. A component lives in its own module
  directory: `mod.rs` holds the struct and its entry; its other files are
  private submodules exposing one entry each.
- Public signatures take and return concrete types: no tuples of more than two
  values; the more an item is used, the more its data gets a named type.
- No magic numbers: a limit or depth is a named constant with a doc comment;
  limits that mean the same share one constant.
- A well-known symbol has one home (`Universe::builtins`, `Defn`); code
  compares symbols, not full-name strings. A name string used more than once
  is a named constant.
- A function that becomes complicated (several cases with logic of their own,
  deep nesting) is split into documented helpers; the steps of a function are
  separated by blank lines. No function over 60 lines (from `fn` to its closing brace).
- `just style` checks the function length and the tuples in `pub fn` signatures (also a
  destructured parameter); a violation not in `tests/style-baseline.tsv` fails `just ci`.
  Fixing one removes its row (`just style --update` re-records).
- Documentation is short: one home per fact.
- Translated code gets the license notice in its file; a new upstream project
  also goes into `NOTICE` and `acknowledges.md`. Designs and ideas taken from
  elsewhere get an entry in `acknowledges.md`, which names projects, not files.

## Tooling

Create and change files with the Write/Edit tools, never with shell
redirection, heredocs or `sed -i`; read them with the Read tool, never with
`cat`, `head`, `tail` or `sed -n`. Those tools are pre-approved, the shell
forms are not. The shell already starts in the repository root:
never `cd`, not even as the first part of a compound command (`cd dir; grep …`
needs approval). Name files by their path from the root instead. Search with the
Grep/Glob tools; where a session lacks them, with `just grep PATTERN [PATHS]` and
`just files NAME [DIR]`, e.g.
`just grep 'def genMethodSig' ref/scala-native/nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenType.scala`.
No literal `$` in a command either: `?` globs stand for Scala's `$` in file names
(`just nir-dump tmp/lowered/x/Test?.nir`, `just nir-cmp FILE 'Test?'`), `.` replaces `\$`
in regexes, and texts go through files (`just mr-create`, `just issue-create`).
This applies to subagents too. Scratch files, dumps and experiments go to the gitignored `tmp/`
in this repo, reference checkouts to `ref/`; never `/tmp` or other
directories outside the repo.

## Commits

Very short messages: one summary line; body only when essential. No
Claude/Anthropic attribution trailers.

## GitLab

Work is tracked in GitLab issues (`reactivecore/scala-interpreter`, `glab`),
with the labels of rcui.

Issues and comments:

- Texts stay short.
- Numbers and bullets rather than paragraphs.
- An issue has these sections, in this order; all but the summary are bullets, and an optional
  section without content is left out:
  1. **Summary**: two to four sentences of prose for a Rust and Scala developer who knows the
     product but not compiler construction.
  2. **Context**: where it belongs (parent issue, research, ADR).
  3. **Problem**
  4. **Example** (optional)
  5. **Acceptance Criteria**: checkable, e.g. named tests or a `just` recipe's result.
  6. **Solution Idea** (optional)
  7. **Notes** (optional): anything else, e.g. what is out of scope.
- An issue expected to take more than ~10 MRs is split into sub-issues; the parent lists them
  as a checklist.
- A bug carries `bug` and one severity label, the highest that fits, decided when it is filed
  and again when it is understood better:
  1. `severity::critical`: a wrong result without an error, i.e. wrong runtime behaviour or an
     unsound program accepted, in code a user writes.
  2. `severity::high`: breaks user code, e.g. a program or library test dotty compiles is
     refused or fails.
  3. `severity::medium`: could break user code, but the case is unlikely in practice.
  4. `severity::low`: unlikely in practice, e.g. a difference seen only in reflection, a
     missing warning without fatal warnings, a latent tree invariant, a CI-only problem, another
     error code than dotty's that makes sense and breaks no user code.
  5. `severity::cosmetic`: same behaviour as dotty, other bytes, tree sharing or message text.
- A release needs no open bug of severity high or higher, and no open bug of severity medium
  that affects a library or application in `docs/tested.md`.
- A release breaks nothing that worked before: no regression, at any severity, in what an
  earlier release compiled or ran (`docs/tested.md`, snapshots, golden files).

Merge requests:

- Review your own code before raising one.
- The title starts with the issue number (`#123`).
- The description summarizes; it does not repeat the issue text.
- The description has these sections, in this order, written as in issues (summary in prose, the
  rest bullets, an optional section without content left out):
  1. **Summary**
  2. **Context**: the issue(s), ADR.
  3. **Problem**
  4. **Example** (optional)
  5. **Solution**: a short note on *how* it was done, measured numbers, named differences from
     dotty with their case.
  6. **Notes** (optional): what is left, out of scope.
- A Draft or WIP MR lists its planned parts as checkboxes, checked once a part is in.
- It carries the checkboxes `Human Code Review` and `Human Test`, which are
  not exclusive:

  ```markdown
  - [ ] Human Code Review
  - [ ] Human Test
  ```
