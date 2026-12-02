# Scivolo

A Scala 3.9 interpreter and compiler for scripts, written in Rust, with no JVM.

- Runs `.scala` and `.sc` scripts, a REPL, and builds native executables.
- Executes Scala Native's NIR with Scala Native's precompiled libraries and C runtime.
- Has its own frontend: dotty's parser, typer and lowering phases, ported to Rust.
- Has a second backend, `scivolo-jvm`: class files, TASTy and jars for the JVM, from the same
  frontend.
- Has a third backend, `scivolo-js`: Scala.js IR for Scala and part of the JavaScript interop,
  linked into JavaScript by the bundled Scala.js linker.

## Status of the project

- **Research and benchmarking project**, not a product. No stability guarantees; not for
  production use.
- **Written by AI agents** (Claude Code): an experiment in how far that approach carries a
  project of this size.
  - Humans chose the goals and the order of work, reviewed code style and tested behaviour.
  - Most code has not been reviewed line by line; it has not been audited for security.
  - Correctness rests on automated checks against upstream: the NIR the frontend writes is
    compared byte for byte with Scala Native's, and the VM runs Scala Native's and dotty's test
    suites (see Progress).
- **The prior art belongs to the Scala and Scala Native teams.** Most of the code is a
  mechanical translation of the Scala 3 compiler (dotty) and of Scala Native's compiler plugin
  and runtime. Their designs and algorithms are kept; Scivolo changes the language and the
  execution model.
- **Translated code is marked:** each such file starts with a license notice naming its upstream
  files; [NOTICE](NOTICE) carries the upstream attributions, [acknowledges.md](acknowledges.md)
  the projects, designs and ideas used.

## Why

- We want scripts that start fast, use little memory and are type-checked.
- We love Scala and want it as a scripting language.
- We want to find out how far an AI-driven port of a compiler and runtime carries.

## Goals

1. **Fast start:** edit-then-run of a small script ≤ 50 ms, about 3x python3's startup;
   CPU-bound code within 3x of CPython.
2. **Byte-exact translation and interpretation:** the own frontend writes the same NIR as
   Scala Native's compiler, byte for byte; the VM prints what Scala Native binaries print.
3. **Fast compilation:** no JVM, no compile server.
4. **Macros without a JVM:** library macros run from their NIR in the VM.

## Progress

Each suite with its numbers and the gaps behind them is in
[docs/conformance.md](docs/conformance.md), speed in [docs/performance.md](docs/performance.md),
projects built with the sbt plugin in [docs/tested.md](docs/tested.md).

- **VM:** Scala Native's unit tests pass, but for the known gaps in docs/conformance.md.
- **Own frontend:** dotty's `tests/run` and `tests/run-macros` pass through parser, typer,
  lowering and VM wherever Scala Native runs them, but for a few the typer refuses.
- **JVM backend:** dotty's `tests/run` and `tests/run-macros` pass on `java -Xverify:all`, but
  for a run-macros test that reflects on a class Scala Native's javalib lacks.
- **Scala 3 from source:** `scivolo-jvm` builds Scala 3's standard library and compiler from
  their sources without any Scala tool or jar
  ([examples/bootstrap-scala-compiler](examples/bootstrap-scala-compiler/README.md)); that
  compiler passes dotty's `tests/run` as the published one does.
- **Libraries from source:** Scala Native's libraries and the com-lihaoyi toolkit compile
  through the own frontend, every file, macros included.
- **Native executables and Scala.js:** most test programs and of dotty's `tests/run`.

Features:

- [x] NIR interpreter with Scala Native's libraries, garbage collector and stack traces
- [x] Java threads as green threads
- [x] Own frontend for the scripting subset; scala-cli as the fallback for the rest
- [x] Scripts with `//> using` directives, dependencies from Maven via Coursier
- [x] REPL with completion, history and dependencies
- [x] Native executables via Cranelift (single-threaded)
- [x] Macros: a subset of `scala.quoted` (Circe's `derives Codec.AsObject` works)
- [x] The com-lihaoyi toolkit (fastparse, mainargs, upickle, pprint, os-lib) in scripts and
      compiled from source
- [x] Startup from a heap snapshot
- [x] JVM backend: class files, TASTy and jars; JDK classes read from the JDK's class files
- [x] Scala.js backend for plain Scala: Scala.js IR, class files and TASTy, linked by `scala-js-ld`
- [x] Scala.js interop: `js.Dynamic`, native JS types, `@JSImport`, non-native JS classes,
      nested ones too, exports
- [x] sbt 1.x plugin for the JVM and Scala.js, incremental through Zinc
- [x] The REPL in the browser (WebAssembly)
- [x] Scala 3's library and compiler built from their sources (bootstrap)
- [x] JVM backend: a unit compiled on several threads (`--threads`)
- [ ] Scala.js: an own linker and optimizer
- [ ] Typer: the rest of Scala 3 (capture checking, experimental features)
- [ ] Macros: the rest of `Quotes`
- [ ] OS threads
- [ ] JIT compiler

## Platforms

- macOS arm64 (development)
- Linux x86-64
- Both tested in GitLab CI and GitHub Actions. Windows is not supported.

## Usage

### Download

The [GitHub releases](https://github.com/reactivecore/scivolo/releases) hold
`scivolo-<version>-<target>.tar.gz` for linux-x86_64, linux-arm64 and macos-arm64.

```sh
tar xzf scivolo-<version>-<target>.tar.gz
export PATH="$PWD/scivolo-<version>-<target>/bin:$PATH"
```

- `bin/` holds `scivolo`, `scivolo-aot`, `scivolo-jvm` and `scivolo-js`; `lib/` what they read,
  the Scala, Scala Native and Scala.js library jars and the Scala.js linker `scala-js-ld` (not
  on linux-arm64, which has no build of it) included. The directory may be moved anywhere.
- `scivolo-aot` needs a C compiler (`cc`) and zlib, `scivolo-jvm` a JDK 17+, the JavaScript of
  `scivolo-js` node, `--dep` Coursier; scala-cli is the optional fallback frontend.

### Build from source

Needs Rust 1.97+, `just`, a C compiler; optional: Coursier (`--dep`), scala-cli (fallback
frontend), a JDK 17+ (`scivolo-jvm`), cargo-nextest (`cargo install cargo-nextest --locked`;
`just test` runs the test binaries in parallel with it).

```sh
just fetch-libs                 # once: Scala Native's library jars into ref/libs
cargo build --release -p scivolo -p scivolo-aot
```

Outside `just`, set `SCIVOLO_LIBS` to `ref/libs`, or let `scivolo` find the jars in the
Coursier cache. `just dist` builds the distribution directory under `tmp/dist`.

### Scripts

```sh
scivolo hello.scala ARGS        # compile through the own frontend (cached), then run
scivolo --main Main app.scala   # choose the main class
scivolo -O -Werror app.scala    # pass a Scala compiler option
scivolo --dep io.circe::circe-parser::0.14.10 app.scala
```

- Also runs as a `#!/usr/bin/env scivolo` shebang.
- The compiled NIR is cached; later runs compile nothing.
- Code the own frontend refuses compiles through scala-cli, with a note on stderr.
- Options, frontends, cache and diagnostics: [docs/scripts.md](docs/scripts.md).

### REPL

```sh
scivolo                         # or: just repl
scivolo --dep io.circe::circe-generic::0.14.10
```

```
Welcome to Scivolo 0.3.0 (target Scala 3.9.0). Type in expressions for evaluation. Or try :help.
> case class P(x: Int)
// defined case class P
> P(1)
val res0: P = P(1)
```

In the browser (WebAssembly, without threads, files or extra jars): try it at
<https://reactivecore.github.io/scivolo/>, or build it yourself (needs the
`wasm32-unknown-unknown` target of rustup):

```sh
just web-dist                                # builds tmp/web-dist/
python3 -m http.server -d tmp/web-dist 8000  # then open http://localhost:8000
```

### Native executables

```sh
scivolo-aot -o hello hello.scala       # from sources, through the own frontend
scivolo-aot --cp DIR -o app Main       # from NIR files in DIR, main class Main
./hello
```

### JVM class files

```sh
cargo build --release -p scivolo-jvm
scivolo-jvm -d out hello.scala                          # class and TASTy files into out/
scivolo-jvm -d app.jar --main-class Main app.scala      # a jar with its manifest
scivolo-jvm --cp lib.jar -d out app.scala               # against a jar's TASTy
java -cp out:ref/libs/scala-library-3.9.0.jar Hello
```

- Runs on Java 17+; reads the JDK classes it needs from the installed JDK.
- Conformance and checks on the JVM: [docs/conformance.md](docs/conformance.md).

### sbt

The sbt 1.x plugin compiles a project's main and test Scala sources with `scivolo-jvm`, or with
`scivolo-js` where sbt-scalajs is enabled, whose `fastLinkJS` / `fullLinkJS` (1.22 or later, as
for dotty 3.9) then link them. The project needs `scalaVersion` 3.9.x.

```scala
// project/plugins.sbt, after `just sbt-plugin-publish-local`
addSbtPlugin("net.reactivecore" % "sbt-scivolo" % "0.3.0")

// build.sbt: a distribution's directory, or the environment's SCIVOLO_HOME
enablePlugins(ScivoloPlugin)
scivoloHome := Some(file("/opt/scivolo-0.3.0-macos-arm64"))
```

- Zinc compiles incrementally: a change recompiles its file and the files its API change
  affects; a program Scivolo refuses fails the compile
  ([ADR 0132](docs/adr/0132-sbt-through-a-zinc-bridge-without-api.md),
  [ADR 0148](docs/adr/0148-zinc-api-as-hashes-in-a-synthetic-classlike.md)).
- `just sbt-plugin-publish-local` publishes it to the local Ivy repository as the release's
  version, outside a release tag as `<version>-SNAPSHOT`; `just sbt-plugin-test` runs its
  scripted tests.

### JavaScript

```sh
cargo build --release -p scivolo-js
just fetch-scala-js-ld                          # in a source build: the linker into tmp/tools
scivolo-js -d out hello.scala                   # Scala.js IR, class and TASTy files into out/
scivolo-js --link fast -d out hello.scala       # also links them into out/main.js
scivolo-js --link full -d out hello.scala       # optimized by the Closure Compiler
node out/main.js
scivolo-js --link fast --module-kind CommonJSModule -d out lib.scala   # a module for require()
scivolo-js --link fast --module-kind ESModule -d out lib.scala         # an ES module, out/main.mjs
```

- JavaScript interop (`scala.scalajs.js`) except the constructs refused by name (`tests/js/refused`).
- Scala.js 1.23.0's libraries and linker, IR 1.22 as dotty 3.9.0 writes it; scala-cli `--js`
  compiles and links against the output directory
  (`--jar out`).
- Conformance and checks on Scala.js: [docs/conformance.md](docs/conformance.md).

### Quirks

Compatibility behaviours for libraries that rely on what a standard Scala compiler need not
support ([ADR 0152](docs/adr/0152-quirks-for-libraries-relying-on-compiler-internals.md)). Every
compiler takes `--quirk NAME` and `--no-quirk NAME`; in sbt, `scalacOptions += "--no-quirk=NAME"`.

| Quirk | Default | What it does |
|---|---|---|
| `izumi-reflect` | on | izumi-reflect's macro (zio's `Tag`) calls dotty compiler members by Java reflection; they are answered from Scivolo's quotes implementation |

## How it works

```mermaid
flowchart LR
  src[script.scala] --> front[parse, type, lower]
  libs[(Scala Native libraries)] --> front
  jdk[(JDK class files)] --> front
  front --> nir[(NIR)]
  nir --> vm[VM: interpreter] --> out[output]
  nir --> aot[AOT: Cranelift] --> exe[native executable]
  libs --> vm
  libs --> aot
  front --> jvm[JVM generator] --> jar[(class files, TASTy, jar)]
  front --> js[Scala.js generator] --> sjsir[(Scala.js IR, TASTy)]
  sjsir --> ld[scala-js-ld] --> mainjs[JavaScript]
```

1. **Parse:** a port of dotty's parser turns the source into syntax trees.
2. **Type:** a port of dotty's typer checks the program against the libraries' TASTy; inline
   methods and macros expand here, macros run in the VM.
3. **Lower:** dotty's later phases simplify the typed trees, then Scala Native's code generator
   turns them into NIR.
4. **Interpret:** the VM runs the NIR with Scala Native's libraries, C runtime and garbage
   collector.
5. **Compile:** `scivolo-aot` compiles the NIR with Cranelift into a native executable.
6. **JVM:** `scivolo-jvm` turns the same lowered trees into class files, TASTy and jars.
7. **JavaScript:** `scivolo-js` turns them into Scala.js IR, beside the JVM generator's class
   files and TASTy; Scala.js's linker `scala-js-ld` links the IR into JavaScript.

Decisions are in [docs/adr/](docs/adr/), research in [docs/research/](docs/research/).

## Development

```sh
just gates                      # fmt, clippy, tests: must pass before every commit
just check                      # every test program against its .check file, with timings
just --list                     # all recipes: oracles, reports, benchmarks
```

Rules for contributors (human or agent): [CLAUDE.md](CLAUDE.md); the crates and the upstream
artifacts the repository checks in: [docs/development.md](docs/development.md). Work is tracked in
GitLab issues.

- Issues and pull requests on the GitHub mirror are welcome; pull requests run GitHub Actions.
- Internal work is ahead of the GitHub mirror: before a large pull request, please open an issue.

## License

Apache-2.0, see [LICENSE](LICENSE) and [NOTICE](NOTICE). Translated code keeps its upstream
license notices; JLine (BSD-3-Clause) and PPrint (MIT) in [licenses/](licenses/).
