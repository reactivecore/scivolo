# ADR 0153 — TASTy files equal dotty's by meaning, quotes byte for byte

Status: accepted · Date: 2026-12-02

## Context
TASTy writes a repeated type or tree as a back reference (`SHAREDtype`, `SHAREDterm`). dotty
decides by object identity which ones are repeated, so the choice follows from where its typer
makes a new object, not from what the program means. Rebuilding that choice takes code in the
typer and the pickler with no other use. A quote's TASTy is a string in the NIR (ADR 0067), a
file's is read only by compilers and tools, which follow the back references.

## Decision
- **Quotes stay byte-identical** to dotty's (ADR 0067): NIR identity with Scala Native is our main
  check of macros, and the quotes' bytes are part of it.
- **Files equal dotty's by meaning**: the header without the UUID, trees, names (by kind and
  parts, so a unique name is not a simple one of the same text), types, positions per tree, source
  paths, annotations, comments and attributes are equal once each back reference stands for the
  tree it refers to, and references to symbols and binders lead to trees that correspond. Name
  order, unused names, addresses and sharing may differ (case 1 of the differences from dotty).
- `just jvm-tasty` and `just lib-tasty` compare this way (`scripts/tasty_compare.py`); sharing is
  reported as a count.
- Code that only follows dotty's sharing in files is removed piece by piece; code quotes need stays.

## Alternatives
- **Both byte-identical**: the simplest check, but the sharing code grows with each place where
  dotty's typer copies a type, and none of it changes what a program does.
- **Both by meaning**: would drop the most code, but every NIR file with a quote would need a
  comparison of its own, and a wrong quote could hide behind it.

## Consequences
- The size of our files may differ from dotty's; it is measured when sharing code goes.
- A reader that depends on sharing (none known) would see a difference.
