# ADR 0158 — File groups in processes, the other files' bodies left out

Status: proposed (spike, #281) · Date: 2026-12-11

## Context
ADR 0147 runs code generation and output writing on universe forks; typing, inlining and macro
expansion stay on one thread. On a cross-built web application under sbt, a clean
`Test/compile` takes 25–29 s with any thread count against dotty's 12 s. Its units spend most of
their time in typing bodies, inlining and the macro VM (main/jvm: 7.8 s, of it 3.7 s inlining
and 2.7 s in 1,201 macro calls). Moving those stages onto forks needs the typer's state split
from the universe, many MRs of work.

## Decision
- **`--processes N`** (`scivolo-jvm`, `scivolo-js`; sbt: `scivoloProcesses`, default 1),
  **experimental and opt-in**, runs the program N times with `--file-group K/N`. Files are dealt
  by size, the largest first, each to the group with the fewest bytes so far
  (`FileGroup::members`, the one place both the stubbing and the output take the groups from).
- **It departs from ADR 0147**, which keeps one universe and output independent of the schedule:
  each process has a universe of its own. The output files are those of one process (`just
  par-check`); what may differ is in the Consequences.
- **The processes agree on names.** A name numbered in the order the unit's bodies are typed gets
  another number where bodies are left out, and a class that implements a trait of another
  group's file must name its members as that group does (#1485). Each process tells the parent
  what it met while its own files were typed, and the parent answers with what all met:
  - `$N$` names (`val (a, b) = …`): by keys every process knows; all number the merged list,
    which is one process's order;
  - other names made while typing (`x$proxy1`, `contextual$1`, macros' `x$macro$1`): a hash of
    those of each prefix one file made while another was typed; a group whose files made them in
    another order leaves the run to one process, unless the file has names of that prefix for inline
    parameters only (`assertion$proxy1`), whose bindings inlining always drops;
  - inline accessors that take their receiver (`inline$x$i2`): as `$N$`, by where they are asked
    for, numbered per file and accessed name;
  - macro annotations in a file whose bodies are left out: the group leaves the run to one
    process without asking.

  Names made after typing are numbered per file in tree order, from the file's own bodies.
- **Other facts of the whole run come from what the processes tell**, not from the trees, as those
  are incomplete: with its verdict each process tells the Java enums its trees seal (a match on
  `Thread.State` in one file makes dotty mark it abstract in the `InnerClasses` of all class files),
  and marks those of all in its class files before it writes them. The sum mirror of a JDK enum has
  its constants in the order the bodies of all files refer to them: a group that asks for it leaves
  the run to one process if a file it left the bodies out of names one of the constants.
- **Every process parses and indexes all files** and types its group's files whole. In the other
  files it replaces each member body by `_root_.scala.Predef.???` and a template's statements by
  one `???` before typing, so macros and inlining run only for its own bodies. Kept are what
  another file's output reads: inline and macro members, members with an inferred type,
  annotated and synthetic members, default getters, constructors, bodies and statements that
  call `super` (super accessors) or, in a file with a sealed class or an enum, define a class (its
  children; a sealed class has none in another file), `js.native`,
  `js.undefined`, `deferred` and `uninitialized` bodies, a given alias of `this` or a name (left
  uncached, so a trait's implementing class has no lazy val of it), imports and exports; a
  template with statements keeps one, so its class still initializes something (`NoInits`). A
  derived instance (`derives`) gets the body `???`.
- **Other files are neither checked, hashed, pickled nor generated**: override checks, unused
  checks, SemanticDB and Zinc's dependencies and hashes take the group's own files only; the classes of the others leave the lowering once lambdas
  and local classes are lifted, but for the base classes of the group's own, whose members mixin
  copies; their class files count by name only, for clashes and `InnerClasses`.
- **A run is left to one process** where a group's output depends on bodies it left out. The group
  stops and tells the parent, which ends all processes and compiles the files itself. So it is for
  macros of the same run: a group stops at the first file suspended for a macro implementation of
  the run, as its classes hold left-out implementations.
  Under `-Yretain-trees` macros may read any body, so each group stops at its start.
- **A process writes its group's output only**, a class counted to the file of the top-level
  class it is in or lifted out of, also a class of inlined code (dotty's compilation unit):
  class files, TASTy, Scala.js IR, SemanticDB, and
  in its report the Zinc records of its classes and its warnings: those the parser, namer or
  typer reported while at a file of the group, wherever positioned (a macro expanded in the
  group may warn in another file), and of the rest those in its files or without a position. An
  IR file of no class refuses the run.
- **All or nothing**: each process tells the parent on stdout, after any output of its macros,
  whether its files are accepted, and writes only after the parent answers that all are, as
  one process writes nothing on a refusal. The parent forwards the rest of the processes'
  stdout.
- **The parent merges**: a process prints its refusals, warnings and fatal refusal as records;
  the parent prints the other stderr of each process (macro output, timings) in group order, an
  output equal to an earlier process's left out, then the messages of all, each whole and each
  text as often as one process prints it, ordered by kind (refusal, warning, fatal), dotty phase, pass (options, parser,
  namer, typer, later) and file. The reports are concatenated, a problem record an earlier group
  wrote left out. Stdout is forwarded byte for byte.
- **One process** where the output is a jar, javac runs after the compile, `scivolo-js` links,
  or under `--leave-out-refused` and `--scala2-report`; at most one process per Scala file.
- **Not taken:**
  - typing and macros on universe forks (ADR 0147's next stages): the same speed-up without
    N parses and indexes, but many MRs;
  - parsing once and passing the trees to the processes: parsing is a small share of a run, and
    the trees would need a serial form;
  - skipping the other files' bodies instead of stubbing them: lowering needs trait setters,
    `var` setters and the bodies `@tailrec` and exports check;
  - groups by package or dependency: the size deal keeps the processes' times close without
    knowing the dependencies.

## Consequences
- Four processes take the web application's units from 6.4–10.2 s to 2.8–4.1 s each; two, six
  and eight are slower than four.
- Memory is N universes and N macro VMs.
- A run left to one process costs up to a group's typing more than one process from the start.
- The report's used names hold names of inline parameters (`assertion$proxy1`) numbered in another
  order; no file defines one, so sbt recompiles the same files.
- A body that one process does not type cannot refuse another's files: a refused file fails the
  run through its own group, and the parent refuses the whole run.
- Each process has its macros' state of its own: a macro that counts its calls in a `var` starts at
  zero in every group, so its expansions differ from those of one process.
- A run that defines macros it calls gains nothing. The output of macros expanded before it is
  left to one process comes twice.
- Messages come in one process's order where it reports them by pass and file; where it does
  not, the order differs: warnings of the lowering at inlined code of another file, and those of
  files compiled in a later run as they call macros of the run, and of an anonymous class in an
  inline method against those of the lowering in earlier files. A refused
  run's refusals come by file, a refusal of another group's file left out where that file's
  group refuses it; one process names several files in one refusal where they fail together,
  several processes may name them apart. A lowering warning at inlined code positioned in
  another group's file is left out. An unpositioned warning of the lowering that two groups
  report once each, as `conversion from Boolean to Int will always fail at runtime.`, comes
  once where one process prints it twice. The output of a macro of the run comes from each
  process that types the bodies calling it. The stage timings of `--timings` come per group,
  unlabelled.
- The processes' stdin carries the parent's answers; each moves it away at its start, so a macro
  that reads stdin finds its end, whatever the run's stdin holds (on Windows it waits for ever). A
  process that ends without a verdict or a message, killed or by a macro's `System.exit`, gets a line
  of the parent with its group and status; the run's status is 1. A process a macro leaves running
  keeps the run open until it closes its stdout.
- Classes whose names differ only in case, from different groups, are written by different
  processes, so which one a case-insensitive file system keeps is not fixed.
