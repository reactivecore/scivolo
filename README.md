# Scivolo

Scivolo is an implementation of the Scala Programming Language in Rust, including a compiler suite and an interpreter.

It targets Scala 3.9.

| Application | Takes | Produces | Use it for |
|---|---|---|---|
| [`scivolo`](#interpreter) | a `.scala` or `.sc` file, or REPL input | the program's output | scripts, the REPL |
| [`scivolo-aot`](#native-compiler) | `.scala` files | a native executable | programs to ship as a binary |
| [`scivolo-jvm`](#jvm-compiler) | `.scala` and `.java` files | class files, TASTy, jars | projects on the JVM |
| [`scivolo-js`](#js-compiler) | `.scala` files | Scala.js IR, TASTy, JavaScript | Scala.js projects |
| [`scivolo-web`](#web-browser) | input in a web page | the program's output | trying Scala without an installation |
| [`scivolo-fetch`](docs/scripts.md#libraries) | Maven coordinates | their jars with dependencies, as `coursier fetch` | libraries for the others |

Test results are in [docs/conformance.md](docs/conformance.md), times in
[docs/performance.md](docs/performance.md), open-source projects built with Scivolo in
[docs/tested.md](docs/tested.md).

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
`scivolo-<version>-<target>.tar.gz` for macos-arm64, linux-x86_64 and linux-arm64. Linux needs
glibc 2.36 or later (Debian 12, Ubuntu 24.04). Windows is not supported.

```sh
tar xzf scivolo-<version>-<target>.tar.gz
export SCIVOLO_HOME="$PWD/scivolo-<version>-<target>"
export PATH="$SCIVOLO_HOME/bin:$PATH"
```

Tool requirements:

| Tool | Usage |
|---|---|
| C compiler (`cc`) and zlib | native executables |
| JDK 17 or later | JVM compiler |
| node | running JavaScript output |
| `scala-js-ld` | linking JavaScript; included, except on linux-arm64 |

The examples below compile this `hello.scala`:

```scala
@main def hello(names: String*): Unit =
  val greeted = if names.isEmpty then List("world") else names
  for name <- greeted do println(s"Hello, $name!")
```

## Interpreter

`scivolo` compiles a file to NIR, Scala Native's intermediate representation, and interprets it
with Scala Native's libraries.

```sh
scivolo hello.scala             # Hello, world!
scivolo hello.scala Ada Grace   # Hello, Ada!  Hello, Grace!
```

- The compiled file is cached; a second run compiles nothing.
- A file may start with `#!/usr/bin/env scivolo`.

Options, the cache and diagnostics: [docs/scripts.md](docs/scripts.md).

Libraries come from Maven, as Scala Native artifacts, fetched by the included `scivolo-fetch`; it
takes repositories, credentials and proxies as [docs/scripts.md](docs/scripts.md#libraries) says.
Macros run in the interpreter, so `derives` works:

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
Welcome to Scivolo 0.3.4 (target Scala 3.9.0). Type in expressions for evaluation. Or try :help.
> case class P(x: Int)
// defined case class P
> P(1)
val res0: P = P(1)
```

## Native-Compiler

`scivolo-aot` compiles the same NIR with Cranelift and links it with Scala Native's C runtime.

```sh
scivolo-aot -o hello hello.scala
./hello Ada                     # Hello, Ada!
```

- Inputs are files or directories; `--main` chooses between several main classes.
- `--dep` and `//> using dep` work as in `scivolo`.
- C libraries that `@link("name")` annotations of the used code name are linked with `-lname`,
  searched in the linker's directories, `/usr/local/lib`, `/opt/local/lib` and `/opt/homebrew/lib`.
- `--native-linking OPTION` (repeatable) and `//> using nativeLinking OPTION…` pass options to `cc`,
  e.g. `-L/opt/homebrew/opt/libpq/lib` for the directory of another library. A relative `-L` is
  resolved against the working directory.
- `--mode debug|release-fast|release-size|release-full` (`release` is `release-full`) and
  `//> using nativeMode MODE` set the build mode as Scala Native's `nativeConfig.mode` does for
  `LinktimeInfo.debugMode` and `releaseMode`; the option overrides the directive, the default is
  the environment variable `SCALANATIVE_MODE`, else `debug`. The release modes inline small methods
  and call directly what has one target, `release-full` also inlines methods that take closures; stack
  traces then lack the inlined frames. [How the optimizer works](docs/aot/optimizer.md).
- A `Thread` is an OS thread, so threads run in parallel. `--no-multithreading` builds a
  single-threaded executable, in which `Thread.start` ends the program; it goes after the next
  release.
- `--gc-initial-heap-size SIZE`, `--gc-max-heap-size SIZE` (e.g. `512M`, `1G`), `--gc-time-ratio`
  and `--gc-max-free-ratio` build the collector's settings in, as Scala Native's
  `garbageCollectorConfig` does; `GC_INITIAL_HEAP_SIZE`, `GC_MAXIMUM_HEAP_SIZE`, `GC_TIME_RATIO`
  and `GC_MAX_FREE_RATIO` still override them when the program starts.

## JVM-Compiler

`scivolo-jvm` writes class files for Java 17 or later, with TASTy, into a directory or, with
`-d app.jar`, a jar.

```sh
scivolo-jvm -d out hello.scala
java -cp "out:$SCIVOLO_HOME/lib/scala/scala-library-3.9.0.jar" hello   # Hello, world!
```

- `--cp` names jars and directories to compile against.
- `.java` files among the inputs are compiled by `javac`.
- `--threads` compiles on several threads.
- `--processes 4` (experimental) compiles in four processes, each writing the classes of a
  quarter of the sources; the others are typed without their method bodies. TASTy UUIDs then
  depend on the split.
- [examples/bootstrap-scala-compiler](examples/bootstrap-scala-compiler/README.md) builds the
  Scala 3 library and compiler from their sources, then compiles with the result.

## JS-Compiler

`scivolo-js` writes Scala.js IR, class files and TASTy. `--link fast` or `--link full` also links
the IR into JavaScript with Scala.js's linker; `full` minifies it.

```sh
scivolo-js --link fast -d out hello.scala
node out/main.js                # Hello, world!
```

- `--module-kind CommonJSModule` or `ESModule` writes a module.
- JavaScript interop (`scala.scalajs.js`): JS types and classes, `@JSImport`, exports and
  `js.dynamicImport`.

## Web Browser

`scivolo-web` is the interpreter as a WebAssembly module, in a page with a REPL and a file editor.
Threads, files and libraries are not available. Try it at
<https://reactivecore.github.io/scivolo/>. To build it, in a checkout with rustup:

```sh
just web-dist                                # builds tmp/web-dist/
python3 -m http.server -d tmp/web-dist 8000  # then open http://localhost:8000
```

## sbt

The sbt plugin (sbt 1.x and 2.x) compiles the main and test sources of every Scala 3.9 project of a build with
`scivolo-jvm`, or with `scivolo-js` where sbt-scalajs (1.22 or later) is enabled. Projects on other Scala
versions, those with a compiler plugin (other than Scala Native's own) and those with
`disablePlugins(ScivoloPlugin)` keep their own compiler.
Scala Native projects (sbt-scala-native 0.5.13, Scala 3.9) compile with `scivolo-aot` into NIR and TASTy
files, without Scala Native's compiler plugin, whose options `forceStrictFinalFields` and
`genStaticForwardersForNonTopLevelObjects` fail the compile, and `scivolo-aot` links the executables of
`run`, `test`, `nativeLinkReleaseFast` and `nativeLinkReleaseFull`; an unchanged link is skipped.
The `mode` becomes scivolo-aot's `--mode`, the heap sizes and ratios of
`garbageCollectorConfig` are built in, and a `nativeConfig` setting it does not support (GC, LTO, the
collector's log level, …) fails the link. Java sources of a Scala Native project are refused.
Zinc compiles incrementally. With
`semanticdbEnabled := true` it writes dotty's SemanticDB files for scalafix and Metals
([differences](docs/conformance.md#semanticdb)).

The plugin is on Maven Central from the release after 0.3.3 on; `just sbt-plugin-publish-local`
publishes it to the local Ivy repository (outside a release tag as `<version>-SNAPSHOT`). Without
`scivoloHome` and `SCIVOLO_HOME`, the plugin downloads the release `scivoloVersion` from GitHub
into Scivolo's cache, once.

```scala
// project/plugins.sbt
addSbtPlugin("net.reactivecore" % "sbt-scivolo" % "0.3.4")
```

```scala
// build.sbt
scalaVersion := "3.9.0"
scivoloHome := Some(file("/opt/scivolo-0.3.4-macos-arm64"))   // default: the environment's SCIVOLO_HOME
ThisBuild / scivoloVersion := "0.3.3"                          // release downloaded without a home; default: the plugin's
ThisBuild / scivoloThreads := 8                                // threads of a compile; default: 4
ThisBuild / scivoloProcesses := 4                              // experimental: processes of a compile; default: 1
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
- `scivolo-aot`: Java threads are OS threads and virtual threads run on them; multi-shot
  continuations are not supported; a program that reaches unsupported code aborts, or hangs on
  Linux.
- `scivolo-js`: the JavaScript interop constructs in [tests/js/refused](tests/js/refused) are
  refused.

### Quirks

Compatibility behaviours for libraries that rely on what a standard Scala compiler need not
support ([ADR 0152](docs/adr/0152-quirks-for-libraries-relying-on-compiler-internals.md)). Every
compiler takes `--quirk NAME` and `--no-quirk NAME`; in sbt, `scalacOptions += "--no-quirk=NAME"`.

| Quirk | Default | What it does |
|---|---|---|
| `izumi-reflect` | on | izumi-reflect's macro (zio's `Tag`) calls dotty compiler members by Java reflection; they are answered from Scivolo's quotes implementation |
| `enumeratum` | on | the macro of enumeratum's value enums (`IntEnum`, `StringEnum`, …) asks dotty's compiler context for `-Yretain-trees`; it gets the option's value, any other use of the context is refused |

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
just refs                       # once: dotty's and Scala Native's sources, the library jars into ref/
just release                    # build scivolo into target/release
just script FILE.scala          # run a script
just run hello                  # run tests/programs/hello from its committed NIR
just check hello                # compare a test program's output with its .check (no name: all)
just gates                      # fmt, clippy, tests: must pass before every commit
just dist                       # build the distribution into tmp/dist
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
