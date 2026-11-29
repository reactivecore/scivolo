# ADR 0148 — Zinc's API as hashes Scivolo computes, in a synthetic `ClassLike`

Status: accepted · Date: 2026-11-26 (#345)

## Context
Zinc's incremental compilation (ADR 0132's bridge) needs, per source, the API of its classes,
their dependencies on other classes and the names they use. Of the API Zinc keeps and compares
only hashes (`HashAPI`, `NameHashing`): one of the class, one per member name and scope, one of a
trait's private fields. dotty's bridge sends the full `xsbti.api` structure (`ExtractAPI`), with
hashes of inline bodies and annotation trees inside it, and the dependencies and used names of
`ExtractDependencies`, both taken before inline calls expand. Scivolo runs as a process and
reports through a file.

## Decision
- Scivolo computes the hashes itself, from its typed trees and symbols: of a class's shell, of the
  signatures of the members of each name and scope, of a trait's private fields; with the bodies
  of inline methods and the arguments of annotations, without positions.
- The bridge carries them to Zinc in a synthetic `ClassLike` that Zinc's own hashing reads: the
  shell's where both the class hash and the class's own name hash read it, one definition per
  name carrying its hash, one private value per trait. Zinc's comparisons run unchanged.
- Dependencies and used names follow dotty's `ExtractDependencies` (and the inline dependencies of
  `Inlining`), checked against dotty run with sbt's callback.
- API and dependencies are extracted where the TASTy is pickled, before inline calls expand, as
  dotty does.
- The bridge compiles only the sources Zinc passes, against the output directory, where the
  classes of the sources not recompiled are.

Alternatives: the full `xsbti.api` structure across the process boundary (the type model three
times: Rust, report format, Java builder; a variant mapped wrongly loses invalidations without an
error); the API the JVM backend sees after lowering (too late for inline bodies and unerased
types); all sources on every change (ADR 0132 before; seconds per edit of an application).

## Consequences
- Zinc's `apiDebug` diffs show hashes, not signatures.
- A class's hashes must not depend on whether its bases come from sources or TASTy: an inherited
  member's annotations and inline body stay out of the subclass's hashes; Zinc invalidates the
  subclass through its inheritance dependency.
- The recompiled set is that of dotty or larger; a missing dependency is a bug (mirrors: filed
  from #345).
- A compile of a subset of the sources must give the classes of the full compile.
