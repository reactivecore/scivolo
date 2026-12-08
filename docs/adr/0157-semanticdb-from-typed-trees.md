# ADR 0157 — SemanticDB is extracted from the typed trees

Status: proposed · Date: 2026-12-07

## Context
scalafix (`RemoveUnused`, `OrganizeImports`), Metals and sbt's `semanticdbEnabled` read the
`.semanticdb` files dotty writes with `-Xsemanticdb` (#347). dotty extracts them in
`ExtractSemanticDB` from the typer's trees, after `ExtractDependencies` and before `PostTyper`,
and adds the run's warnings at the end (`AppendDiagnostics`). The format is protobuf
(`semanticdb.proto`), written by ScalaPB-generated classes.

## Decision
- **Where**: a typer component (ADR 0113) in `crates/typer/src/semanticdb/`, one extractor per
  source, run over the typed trees at the hook of `ExtractDependencies` in `Finish::expand`:
  after typing, before synthetic members, pickling and inline expansion, as dotty's phase.
  scivolo-jvm writes `META-INF/semanticdb/<path>.semanticdb` under `-semanticdb-target`, else
  under `-d`; none into a jar.
- **Encoding**: a hand-written protobuf writer of the few wire types used (varint, length
  delimited), fields in ScalaPB's order, so the files are byte-equal to dotty's.
- **Slices** (plan on #347): header (schema, uri, text, language, md5); symbol names;
  occurrences of definitions, then of references; `SymbolInformation`; types and signatures;
  diagnostics; synthetics. Each slice is checked field by field against dotty's files
  (`just semanticdb-cmp`).
- **Diagnostics**: selected from the run's shown warnings when the file is written: those with a
  position in the file, without those dotty reports in erasure or later (each diagnostic names
  the phase of dotty that reports it; a unit's are ordered by it), newest first, as dotty's
  reporter lists them when `AppendDiagnostics` runs.
- **Not ported**: dotty's printers and parsers (`PPrint`, `Tools.metac`, `Descriptor`), the
  reader of the files (diagnostics are added once, when the file is first written), output
  into a jar, Java sources, best-effort compilation.

## Alternatives
- A protobuf crate (`prost`): rejected, a build-time code generator and a dependency for about
  60 lines of writer.
- Extraction from TASTy after compiling: rejected, TASTy lacks what the typer's trees keep
  before inlining (inlined calls, synthetic spans, local symbols as dotty numbers them).

## Consequences
- The first slice writes the header only: the files satisfy tools that read `md5` and `uri`;
  symbols and occurrences follow.
- `-sourceroot` other than the working directory is refused, since the TASTy of the sources
  names them relative to the working directory.
