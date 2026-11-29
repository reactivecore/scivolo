# ADR 0129 — A Scala.js backend in its own crates, linked by the official linker first

Status: accepted · Date: 2026-11-20

## Context
Issue #170 asks for a JavaScript backend compatible with Scala.js: our output must link with
published Scala.js libraries, fast for the edit loop and optimized for release. dotty `-scalajs`
writes per class a `.sjsir` (Scala.js IR) beside the `.class` and `.tasty`; the Scala.js linker
turns the IR of a program and its libraries into JavaScript. dotty runs the same phases for the
JVM and Scala.js but a few (`LazyVals`, `ExpandSAMs`, `Dependencies`, `CompleteJavaEnums`,
`TypeTestsCasts`, `Erasure`'s closures) and adds `GenSJSIR` beside `GenBCode`. A linker port is
about 21,000 Scala lines without its optimizer (11,000 more); the official one exists as a
native image without a JVM (`scala-js-ld`, scala-js-cli, BSD-3-Clause).

## Decision
- `crates/sjsir` (`sjsir`): a port of Scala.js's IR library (`org.scalajs.ir`) for IR 1.22: model,
  writer, reader, hasher; no dependency on our crates.
- `crates/js` (`jsgen`, bin `scivolo-js`): a port of dotty's `JSCodeGen` from the lowered trees,
  as `crates/jvm` ports `GenBCode` (ADR 0101). It writes `.sjsir`, the `.class` files of the JVM
  generator and the `.tasty` files, as dotty does, so that our jars stay interchangeable: dotty
  runs a library's macros from its `.class` files.
- `Backend::Js` lowers as `Backend::Jvm` but where dotty's `-scalajs` lowers otherwise.
- The oracle is dotty's IR, byte for byte (`just js-check`; `scripts/sjsir.scala` reads, prints
  and checks IR through Scala.js's own library), and the linked program's output under node.
- JavaScript comes from the bundled `scala-js-ld` in both modes (#304); an own linker for the
  edit loop (#306) and an own optimizer (#307) replace it later.

## Consequences
- The distribution carries the 56 MB `scala-js-ld` until #307; there is none for Linux arm64.
- IR is pinned to 1.22, which dotty 3.9.0's bundled IR writer emits also against the Scala.js
  1.23.0 libraries; libraries and linker are 1.23.0 (#480), and a linker reads IR up to its own
  version only.
