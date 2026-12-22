# Features

The main features of Scivolo: done (`[x]`), partly done (`[~]`) and planned (`[ ]`), with their
GitLab issue. How far each one matches dotty: [conformance.md](conformance.md); projects that
build: [tested.md](tested.md).

## Language

| Status | Feature | GitLab Issue Id |
|---|---|---|
| [x] | The Scala 3.9 language, as the Scala 3 compiler (dotty) accepts it | #32 |
| [x] | Libraries compiled by Scala 3, Scala 2.13 or Java | #28, #239, #272 |
| [x] | Macros, quotes and `inline` | #40, #82 |
| [x] | `derives` and `Mirror` | #43 |
| [x] | Match types | #39 |
| [x] | GADT pattern matching | #41 |
| [x] | `Dynamic` | #42 |
| [x] | SemanticDB output, for scalafix and IDEs | #347 |
| [~] | Explicit nulls (`-Yexplicit-nulls`) | #44 |
| [~] | Errors and warnings as dotty reports them, with its error codes and `-W` lints | #110, #737 |
| [ ] | Scala 3.9.1 | #1134 |
| [ ] | Capture checking | #45 |
| [ ] | `-rewrite` of source files | #346 |
| [ ] | Debugger (Debug Adapter Protocol) | #54 |

## Interpreter (`scivolo`)

| Status | Feature | GitLab Issue Id |
|---|---|---|
| [x] | Runs `.scala` and `.sc` scripts, compiled once and cached, also with `#!/usr/bin/env scivolo` | #2 |
| [x] | Libraries from Maven with `//> using dep` and `--dep`, no coursier needed | #118, #126 |
| [x] | REPL with history, highlighting and commands | #37, #68 |
| [~] | REPL tab completion: members and commands, not yet plain names, imports and types | #69 |
| [ ] | Programs of several source files | #1108 |
| [ ] | C libraries named by `@link` | #1045 |
| [ ] | Virtual threads | #1019 |
| [ ] | Faster start from a snapshot of the started runtime | #9 |
| [ ] | JIT compiler | #13 |

## Native executables (`scivolo-aot`)

| Status | Feature | GitLab Issue Id |
|---|---|---|
| [x] | Native executables with Scala Native's libraries, without LLVM; a C compiler links them | #113, #168 |
| [x] | C libraries named by `@link` | #217 |
| [x] | Threads run in parallel (OS threads) | #596 |
| [x] | Virtual threads | #1018 |
| [x] | Release builds with an optimizer (`--mode release`) | #1105 |

## JVM (`scivolo-jvm`)

| Status | Feature | GitLab Issue Id |
|---|---|---|
| [x] | Class files for Java 17 or later, with TASTy, as directory or jar | #142 |
| [x] | Mixed Java and Scala sources | #242 |
| [x] | Compiles the Scala standard library and the Scala 3 compiler, also without an installed Scala | #222, #223, #330 |
| [ ] | Libraries from Maven with `--dep`, also for `scivolo-js` | #598 |

## JavaScript (`scivolo-js`) and the browser (`scivolo-web`)

| Status | Feature | GitLab Issue Id |
|---|---|---|
| [x] | Scala.js IR, linked to JavaScript | #304 |
| [x] | JavaScript interop: JS types and classes, imports, exports | #305 |
| [ ] | Faster JavaScript linking, also on Linux arm64 | #306 |
| [x] | Interpreter, REPL and file editor in the browser, as WebAssembly, [online](https://reactivecore.github.io/scivolo/) | #283, #309, #299 |

## Build tools

| Status | Feature | GitLab Issue Id |
|---|---|---|
| [x] | sbt plugin for JVM projects, sbt 1 and sbt 2 | #169 |
| [x] | Incremental compilation in sbt | #340, #345 |
| [x] | Scala.js projects in sbt | #373 |
| [x] | Scala Native projects in sbt | #1078 |
| [x] | sbt plugin on Maven Central | #342 |
| [ ] | Mill plugin | #145 |
| [ ] | Install with `cargo install` (crates.io) | #141 |

## Libraries and platforms

| Status | Feature | GitLab Issue Id |
|---|---|---|
| [x] | com-lihaoyi libraries (os-lib, upickle, mainargs, fastparse, pprint) | #144 |
| [x] | SoftwareMill libraries (Ox, Tapir, sttp) | #225 |
| [~] | Typelevel libraries: Cats builds and passes its tests, doobie partly | [tested.md](tested.md) |
| [~] | Typesafe libraries: Pekko and Play JSON build and pass their tests, Slick not yet | #224 |
| [~] | Releases for macOS arm64, Linux x86-64 and Linux arm64; Linux needs glibc 2.43 | #232, #1278 |
| [ ] | Windows | #31 |
