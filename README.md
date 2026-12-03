# Scivolo

Scivolo is a fast and complete implementation of the Scala Programming Language in Rust: Interpretation and Compilation.

It targets Scala 3.9. Parser, typer and lowering are ports of dotty's, shared by five applications:

| Application | Takes | Produces | Use it for | State |
|---|---|---|---|---|
| [`scivolo`](#scivolo-interpreter) | a `.scala` or `.sc` file, or REPL input | the program's output | scripts, the REPL | runs dotty's and Scala Native's test suites; threads share one OS thread |
| [`scivolo-aot`](#scivolo-aot-native-executables) | `.scala` files | a native executable | programs to ship as a binary | builds most test programs; single-threaded |
| [`scivolo-jvm`](#scivolo-jvm-class-files) | `.scala` and `.java` files | class files, TASTy, jars | projects on the JVM | builds Scala 3's library and compiler from source |
| [`scivolo-js`](#scivolo-js-javascript) | `.scala` files | Scala.js IR, TASTy, JavaScript | Scala.js projects | runs Scala.js's test suite; links with Scala.js's linker |
| [`scivolo-web`](#scivolo-web-the-browser) | input in a web page | the program's output | trying Scala without an installation | REPL and single files; no threads, files or libraries |

The test suites behind these states, with their results, are in
[docs/conformance.md](docs/conformance.md), times in [docs/performance.md](docs/performance.md),
open-source projects built with Scivolo in [docs/tested.md](docs/tested.md).

Scivolo is a research project by [Reactive Core GmbH](https://reactivecore.de), not for production
use:

- It is written by AI agents (Claude Code). Humans chose the goals, reviewed code style and tested
  behaviour; most code has not been reviewed line by line, and it has not been audited for security.
- Most of the code is a translation of the Scala 3 compiler (dotty) and of Scala Native's compiler
  plugin and runtime; the designs and algorithms are theirs. See
  [acknowledges.md](acknowledges.md) and [NOTICE](NOTICE).
- Correctness rests on automated comparison with upstream.

## Install

The [GitHub releases](https://github.com/reactivecore/scivolo/releases) hold
`scivolo-<version>-<target>.tar.gz` for macos-arm64, linux-x86_64 and linux-arm64. Windows is not
supported.

```sh
tar xzf scivolo-<version>-<target>.tar.gz
export SCIVOLO_HOME="$PWD/scivolo-<version>-<target>"
export PATH="$SCIVOLO_HOME/bin:$PATH"
```

`bin/` holds `scivolo`, `scivolo-aot`, `scivolo-jvm` and `scivolo-js`, `lib/` the libraries they
read. The directory may be moved. Some uses need another program:

| For | Needs |
|---|---|
| libraries with `--dep` or `//> using dep` | [Coursier](https://get-coursier.io) (`coursier` or `cs`) |
| `.sc` files and scripts Scivolo refuses | [scala-cli](https://scala-cli.virtuslab.org) |
| `scivolo-aot` | a C compiler (`cc`) and zlib |
| `scivolo-jvm` | a JDK 17 or later |
| running the output of `scivolo-js` | node |

`scivolo-js --link` uses the linker `scala-js-ld` in `lib/`, which linux-arm64 has no build of.

The examples below compile this `hello.scala`:

```scala
@main def hello(names: String*): Unit =
  val greeted = if names.isEmpty then List("world") else names
  for name <- greeted do println(s"Hello, $name!")
```

## scivolo: interpreter

`scivolo` compiles a file to NIR, Scala Native's intermediate representation, and interprets it
with Scala Native's libraries.

```sh
scivolo hello.scala             # Hello, world!
scivolo hello.scala Ada Grace   # Hello, Ada!  Hello, Grace!
```

- The compiled file is cached; a second run compiles nothing.
- A file may start with `#!/usr/bin/env scivolo`.
- `.sc` files, and files the frontend refuses, are compiled by scala-cli, with a note on stderr.

Options, the cache and diagnostics: [docs/scripts.md](docs/scripts.md).

Libraries come from Maven, as Scala Native artifacts. Macros run in the interpreter, so `derives`
works:

```scala
//> using scala 3.9.0
//> using dep io.circe::circe-generic::0.14.10
//> using dep io.circe::circe-parser::0.14.10
import io.circe.*
import io.circe.parser.decode

case class Person(name: String, age: Int) derives Codec.AsObject

@main def json(): Unit =
  println(decode[Person]("""{"name": "Ada", "age": 36}"""))   // Right(Person(Ada,36))
```

Without a file, `scivolo` starts the REPL, with completion, highlighting and history;
`scivolo --dep COORDINATE` adds a library to it.

```
Welcome to Scivolo 0.3.0 (target Scala 3.9.0). Type in expressions for evaluation. Or try :help.
> case class P(x: Int)
// defined case class P
> P(1)
val res0: P = P(1)
```

## scivolo-aot: native executables

`scivolo-aot` compiles the same NIR with Cranelift and links it with Scala Native's C runtime.

```sh
scivolo-aot -o hello hello.scala
./hello Ada                     # Hello, Ada!
```

- Inputs are files or directories; `--main` chooses between several main classes.
- `--dep` and `//> using dep` work as in `scivolo`.

## scivolo-jvm: class files

`scivolo-jvm` writes class files for Java 17 or later, with TASTy, into a directory or, with
`-d app.jar`, a jar.

```sh
scivolo-jvm -d out hello.scala
java -cp "out:$SCIVOLO_HOME/lib/scala/scala-library-3.9.0.jar" hello   # Hello, world!
```

- `--cp` names jars and directories to compile against.
- `.java` files among the inputs are compiled by `javac`.
- `--threads` compiles on several threads.
- [examples/bootstrap-scala-compiler](examples/bootstrap-scala-compiler/README.md) builds the
  Scala 3 library and compiler from their sources, then compiles with the result.

## scivolo-js: JavaScript

`scivolo-js` writes Scala.js IR, class files and TASTy. `--link fast` or `--link full` also links
the IR into JavaScript with Scala.js's linker; `full` minifies it.

```sh
scivolo-js --link fast -d out hello.scala
node out/main.js                # Hello, world!
```

- `--module-kind CommonJSModule` or `ESModule` writes a module.
- JavaScript interop (`scala.scalajs.js`): JS types and classes, `@JSImport`, exports and
  `js.dynamicImport`.

## scivolo-web: the browser

The interpreter as a WebAssembly module, in a page with a REPL and a file editor. Try it at
<https://reactivecore.github.io/scivolo/>. To build it, in a checkout with rustup:

```sh
just web-dist                                # builds tmp/web-dist/
python3 -m http.server -d tmp/web-dist 8000  # then open http://localhost:8000
```

## sbt

The sbt 1.x plugin compiles the main and test sources of a Scala 3.9 project with `scivolo-jvm`, or
with `scivolo-js` where sbt-scalajs (1.22 or later) is enabled. Zinc compiles incrementally.

The plugin is not on Maven Central: in a checkout of the release's tag, `just
sbt-plugin-publish-local` publishes it to the local Ivy repository (in another checkout as
`<version>-SNAPSHOT`).

```scala
// project/plugins.sbt
addSbtPlugin("net.reactivecore" % "sbt-scivolo" % "0.3.0")
```

```scala
// build.sbt
scalaVersion := "3.9.0"
enablePlugins(ScivoloPlugin)
scivoloHome := Some(file("/opt/scivolo-0.3.0-macos-arm64"))   // default: the environment's SCIVOLO_HOME
```

`sbt run` then prints `Hello, world!` with `hello.scala` in `src/main/scala`.

## Limits

A program outside these limits is usually refused with a reason. Details and known differences:
[docs/conformance.md](docs/conformance.md).

- Language: Scala 3.9 only. The capture checker does not run; some constructs are refused.
- Errors: not every program dotty rejects is rejected yet.
- Macros: a subset of `scala.quoted`. They run on Scala Native's library, also for the JVM and
  Scala.js.
- `scivolo` and `scivolo-aot`: the Java library is Scala Native's, without most of reflection.
- `scivolo`: an interpreter without a JIT compiler; Java threads are green threads on one OS thread.
- `scivolo-aot`: no threads; a program that reaches unsupported code aborts, or hangs on Linux;
  some `@static` fields do not get their initial value.
- `scivolo-js`: the JavaScript interop constructs in [tests/js/refused](tests/js/refused) are
  refused.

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
  src[Scala sources] --> front[parse, type, lower]
  libs[(library TASTy)] --> front
  front --> nir[(NIR)]
  nir --> vm["scivolo, scivolo-web"] --> out[output]
  nir --> aot[scivolo-aot] --> exe[native executable]
  front --> jvm[scivolo-jvm] --> jar[(class files, TASTy, jar)]
  front --> js[scivolo-js] --> sjsir[(Scala.js IR)]
  sjsir --> ld[scala-js-ld] --> mainjs[JavaScript]
```

## Development

```sh
just fetch-libs                 # once: the library jars into ref/libs
just dist                       # build the distribution into tmp/dist
just gates                      # fmt, clippy, tests: must pass before every commit
just --list                     # all recipes
```

- Needs Rust 1.97 or later, `just`, python3 and a C compiler; optional: cargo-nextest for `just
  test`, the programs under [Install](#install).
- The crates: [docs/development.md](docs/development.md). Decisions: [docs/adr](docs/adr/README.md).
  Rules for contributors, human or agent: [CLAUDE.md](CLAUDE.md). Bugs found in dotty and Scala
  Native: [docs/upstream-bugs.md](docs/upstream-bugs.md).
- CI runs on macOS arm64 and Linux x86-64; the linux-arm64 distribution is built and checked with
  one program.
- Issues and pull requests on the [GitHub mirror](https://github.com/reactivecore/scivolo) are
  welcome. Work is tracked in GitLab, ahead of the mirror: before a large pull request, please open
  an issue.

## License

Apache-2.0, see [LICENSE](LICENSE) and [NOTICE](NOTICE). Translated code keeps its upstream
license notices; JLine (BSD-3-Clause), PPrint (MIT) and the bundled Scala.js linker's notice in
[licenses/](licenses/).
