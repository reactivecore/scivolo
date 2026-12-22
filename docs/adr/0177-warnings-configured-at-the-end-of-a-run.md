# ADR 0177 — Warnings are configured at the end of a run

Status: accepted · Date: 2026-12-22

## Context
dotty decides on each warning when it is reported (`Reporter.issueIfNotSuppressed`): `@nowarn`
silences it, a `-Wconf` rule makes it an error, info or nothing, and a deprecation, feature or
unchecked warning without its option only counts in a summary. Warnings of a file reported before
its `@nowarn` annotations are typed wait until they are. Our warnings come from the scanner, the
typer, the inliner and the lowering, in several processes and typings of a run, and some are
dropped or moved again (trials, refused files, scripts). #110 needs fatal-warning builds to pass
and fail as dotty's.

## Decision
- A diagnostic carries its category and origin; the typer records each `@nowarn` annotation (its
  range and filter) beside the diagnostics.
- The driver applies `@nowarn`, `-Wconf` and the summaries once, to the run's warnings, before
  dotty's `UniqueMessagePositions` (`lower::reporting`).
- `-Wconf` and `@nowarn` patterns are matched by the `regex-lite` crate; a pattern it does not take
  is reported as one that does not parse.

## Alternatives
- Deciding when a warning is reported, as dotty does: every reporter of warnings would need the
  run's `@nowarn` annotations, also those of files typed later, and the warnings dropped with a
  trial would still have marked annotations used.
- Java's regular expressions: not in the frontend; the patterns used for warnings are plain.

## Consequences
- A warning reported after the driver's reporting (case collisions of class files) is not
  configured.
- `-Wconf:any:verbose` and `@nowarn("v")` show plain warnings, without the filters that match.
