# Development

The layout of the repository and the upstream artifacts it checks in. Commands are in the
[README](../README.md#development) and `just --list`, rules in [CLAUDE.md](../CLAUDE.md).

## First hour

1. `just refs`, then `just release`.
2. `just script FILE.scala` runs a script; `just run hello` runs `tests/programs/hello` from its NIR.
3. `just check hello` compares a test program with its `.check`; `just gates` runs what CI requires
   before a commit.
4. Read [CLAUDE.md](../CLAUDE.md), the [ADR index](adr/README.md) and [conformance](conformance.md).

## Crates

The package in `crates/<dir>` is `scivolo-<dir>` (`crates/scivolo` is `scivolo`).

| Dir | Purpose |
|---|---|
| `scivolo` | The CLI: runs scripts, starts the REPL. |
| `aot` | `scivolo-aot`: builds native executables. |
| `syntax` | Parser. |
| `typer` | Typer. |
| `tasty` | Reads the libraries' TASTy. |
| `lower` | Lowering to NIR. |
| `macros` | Runs macros in the VM. |
| `repl` | The REPL. |
| `web` | The REPL as a WebAssembly module for the page in `web/`. |
| `vm` | The NIR interpreter. |
| `names` | The standard names of Scala members and the names built from them. |
| `nir` | Reads and writes NIR. |
| `jvm` | `scivolo-jvm`: the JVM backend. |
| `classfile` | Reads and writes class files. |
| `js` | `scivolo-js`: the Scala.js backend. |
| `sjsir` | Reads and writes Scala.js IR. |
| `libs` | Finds the library jars and fetches dependencies. |
| `dist` | Finds the files of an installed distribution. |
| `libimage` | The cached image of the libraries. |
| `snrt` | Builds Scala Native's C runtime. |
| `nir-dump` | Prints NIR files; a development tool. |
| `version` | The version the programs report, with the commit outside a release tag. |
| `testprograms` | Compiles a backend's test programs as units and reads their runs from one process; tests only. |

Outside the crates:

- `overlay/src`: Scala sources that fix or add library members.
- `native/`: Scala Native's C runtime sources.
- `sbt-plugin/`: the sbt plugin and its compiler bridge.
- `tests/`: test programs, REPL transcripts, AOT programs; `spikes/`: throwaway experiments.

## Checked-in upstream artifacts

| Path | What | Rebuilt by |
|---|---|---|
| `native/` | Scala Native 0.5.13's C runtime (nativelib, javalib, posixlib, clib), copied; patched files marked | by hand, checked by `just native-stale` |
| `libs/javalib-tasty-0.5.13.jar` | TASTy of Scala Native's javalib, which the published jar lacks, as our frontend pickles it | `just javalib-tasty` |
| `libs/jdk-stubs.jar`, `libs/jdk-declarations.jar` | TASTy of the JDK declarations the libraries use | `just jdk-stubs` |
| `libs/jdk-stubs/JdkConstants.scala`, `JdkClassConstants.scala` | The JDK's constants | `python3 scripts/jdk_constants.py` |
| `tests/programs/*/` | NIR and expected output of each test program, compiled by Scala Native | `just program-update NAME` |
| `overlay/nir` | NIR of `overlay/src`, compiled by Scala Native | `just overlay` |
| `tests/macros/lib/macros.jar`, `crates/*/tests/**` jars, `.nir`, `.tasty` | Test fixtures compiled by dotty or Scala Native | `just macro-fixture`, `just inline-fixture` |

The library jars themselves are not checked in: `just fetch-libs` downloads them from Maven
Central and checks their SHA-256.

## Recorded results

`just snapshot-diff` with the `lower` oracle needs
`tmp/dotty/3.9.0-0.5.13/results.tsv` in the checkout that runs it (`just dotty-build`, then
`just dotty-report`); the `lib` oracle compares `just lib-compile all`.
