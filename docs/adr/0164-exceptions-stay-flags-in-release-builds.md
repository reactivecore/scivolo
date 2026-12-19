# ADR 0164 — Exceptions stay flags in release builds

Status: accepted · Date: 2026-12-18

## Context
An exception is a flag that the caller checks after each call (ADR 0028); each function also checks the
stack and polls for a collection at entry. Scala Native unwinds with tables and has no check after a
call. With the optimizer (ADR 0163) these checks are a larger part of what is left, so #1105 measured
builds without them.

## Decision
- Release builds keep the flag and the check after each call.
- The way to fewer checks is fewer calls: inlining, loads instead of load functions, known targets.

Cycles of release-full builds without a check, relative to one with all (macOS arm64):

| Program | no exception check | no stack check | no poll at entry | none of them |
|---|---:|---:|---:|---:|
| collections | 0.95 | 0.99 | 0.95 | 0.85 |
| loops | 0.95 | 1.01 | 1.00 | 0.96 |
| calls | 1.00 | 1.00 | 1.00 | 0.68 |

Without exception checks the executable of `collections` is 8 % smaller (5.54 instead of 6.03 MB).

## Alternatives
- Unwinding with tables: saves 5 % at most in these programs; needs call-site tables, a personality
  routine for each platform and landing pads, makes a throw slower, and debug and release builds would
  have two exception mechanisms.
- No stack check in functions that call nothing: they have none already.
- Scala Native's rule for polls, none in small methods without a loop: possible on its own, not decided
  here.

## Consequences
- The optimizer may inline methods with handlers, as a handler is ordinary control flow.
- A throw costs a return through each frame, not a table search.
