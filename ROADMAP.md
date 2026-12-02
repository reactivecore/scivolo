# Roadmap — a fast Scala 3.9 interpreter in Rust

Goal: run Scala 3.9.0 scripts with no JVM, **≤ 50 ms end to end after an
edit** (stretch goal: 20 ms, which is python3's startup). Coverage should
equal the Scala Native subset and be proven with the suites Scala Native
passes. Precompiled libraries must be usable. A JVM bytecode backend shares the frontend.

Measured results are in [docs/conformance.md](docs/conformance.md) (suites) and
[docs/performance.md](docs/performance.md) (speed); spike results in `spikes/*/README.md`.
The architectural decision is [ADR 0001](docs/adr/0001-nir-shaped-execution-ir.md); the
data flow is in the README's "How it works". `README.md` summarizes the goals and the
progress: update it with this file.

## Phase 0 — research and spikes (done)

- [x] Baseline latency (`spikes/00-baseline`): scala-cli is far from the goal; Scala Native
      binaries start fast but take seconds to build.
- [x] TASTy reader in Rust (`spikes/01`): the whole stdlib decodes, fast enough to read lazily.
- [x] Parser evaluation (`spikes/02`): tree-sitter-scala misparses some input
      silently. Port dotty's parser instead.
- [x] Native dotc via scalino (`spikes/03`): macros mostly work, but too slow for the primary
      path; not used.
- [x] NIR reader in Rust (`spikes/04`): all library files decode; output matches Scala
      Native's own printer byte for byte.
- [~] Minimal TASTy evaluator (`spikes/05`): superseded by ADR 0001, but
      documents what TASTy lacks for execution.

## Phase 1 — NIR VM: "run what Scala Native runs" (done)

`crates/vm` interprets NIR with Scala Native's precompiled libraries and its C runtime built
from `native/` (`crates/snrt`), through a library image (ADR 0005). Immix collects memory
([ADR 0004](docs/adr/0004-immix-garbage-collector.md)); Java threads run as green threads
([ADR 0003](docs/adr/0003-green-threads-first.md)); stack traces come from the interpreter's
frames. Results per suite: [docs/conformance.md](docs/conformance.md).

| M | Suite | Status |
|---|---|---|
| M1 | hello, `moderate.scala`, `cpu.scala` | pass |
| M2 | SN `unit-tests/shared` language tests | pass |
| M3 | SN unit tests | pass but for the gaps in docs/conformance.md |
| M4 | dotty `tests/run`, compiled by Scala Native | fail only where Scala Native fails |
| M5 | scala/scala `test/junit` | pass for the files that compile with Scala 3 |

Exit criteria (met): M2 passes, M3 above 80%, a cached hello ≤ 20 ms, `cpu.scala`
within 3× of CPython, on the M4 Pro reference machine.

Open: OS threads (a concurrency-safe heap, caches and callback table).

## Phase 2 — startup and speed (in part)

Measurements and the ranked list of speed ideas: [docs/performance.md](docs/performance.md).
Done: the library image (ADR 0005), per-site caches, fused instructions, tier-up with guarded
inlining (ADR 0006).

- **Heap snapshot** (done, #9, ADR 0034): the initialized runtime's heap, written after a
  training run and restored at start, also for the REPL. Next: decoded definitions and lowered code in the snapshot.
- **Precise roots.** Typed slot maps would make frame scanning precise (ADR 0004); MMTk stays
  the alternative collector.
- **Optional JIT.** A Cranelift baseline tier for hot methods.

## Phase 3 — own Rust frontend: no JVM, no compile step

Exit criterion (met): editing and then running `moderate.scala` takes ≤ 50 ms with no
JVM (`just bench-edit`). Measured by dotty's `tests/run` through typer, lowering and VM
(`just dotty-lower-report`, docs/conformance.md).

1. **Parser** (`crates/syntax`): ports of dotty's `Scanners`, `Parsers`, `Desugar` and
   `DesugarEnums` (`just syntax-report`). Open: `-Wconf`.
2. **Symbols from TASTy** (`crates/tasty`, [research 08](docs/research/08-tasty-symbols.md)):
   lazily loaded symbols and types of the standard library and javalib, subtyping, erasure,
   bridges.
3. **Typer for the scripting subset** (`crates/typer`): inference, overloads, implicits and
   givens, extension methods, unions, inlining (ADR 0020), match types, mirrors and `derives`
   (`just typer-report`). Unsupported input is refused, never compiled silently wrong.
4. **Lowering** (`crates/lower`): dotty's phases from FirstTransform to Constructors and
   nscplugin's NIR generation; the test programs match Scala Native's NIR byte for byte, but
   those `tests/programs/not-lowered.txt` leaves out (`just nir-cmp`).
5. **REPL** (`crates/repl`, ADR 0012): matches dotty 3.9 on the transcripts in `tests/repl`
   (`just repl-oracle`) but for the typer's error messages.
6. **Differential testing.** Run M2–M5 through the own frontend and through dotc, and compare.

## Phase 4 — macros without a JVM (started)

Status (#40, ADR 0029): macro calls expand in scripts, the REPL and native
executables. A library macro runs from its NIR in the VM; its quotes are unpickled into the
typer's trees. Macro libraries compile from source, their quotes pickled to TASTy as dotty does
([research 43](docs/research/43-pickle-quotes.md)). Typed-hole quote patterns and a
`quotes.reflect` subset work; the rest of `Quotes` is refused by name. Macro annotations expand
in the inlining. Circe 0.14.10's `derives Codec.AsObject` and the com-lihaoyi
libraries work (`just dotty-lower-report "" run-macros`).

## Phase 5 — precompiled code and wider reach

- **Native executables** (done, #113, [ADR 0028](docs/adr/0028-native-executables-via-cranelift.md)):
  `scivolo-aot` builds sources or NIR into single-threaded executables with Cranelift (`just aot-src-all`).
- **Third-party libraries** (done): `--dep` loads `_native0.5_3` jars as NIR plus TASTy, fetched
  by Coursier.
- **AOT for libraries.** Compile hot stdlib NIR ahead of time, callable from interpreted code.
- **JVM bytecode backend** (done in its first scope, [ADR 0101](docs/adr/0101-jvm-backend-crates.md),
  [research 46](docs/research/46-jvm-backend.md)): `scivolo-jvm` writes class version 61 with
  stack map frames, TASTy per top-level class
  ([ADR 0105](docs/adr/0105-jvm-tasty-from-the-typer.md)) and jars scala-cli compiles against;
  JDK classes and members javalib lacks come from the JDK's class files (ADR 0106, 0107). dotty's
  `tests/run`, `tests/run-macros` (macros run from NIR lowered from their TASTy, ADR 0130) and
  `tests/programs` on the JVM: docs/conformance.md. Open:
  - what ADR 0107 does not enter;
  - the crash and JVM refusals listed in docs/conformance.md;
  - TASTy as dotty's: type sharing, positions, the trees ADR 0105 refuses;
  - JVM jars on the classpath (`--dep`, scalac's class files) through the class file reader;
  - the standard library as a target; NIR generation out of `crates/lower` into `crates/nirgen`.

  Compile targets are tracked as issues labelled `compile-target`.

## Next

Compatibility first, in order of the tests it unblocks; startup comes last and must not get
slower meanwhile:
1. **Typer groups** ([research 37](docs/research/37-refusals-after-1023.md)): the typer
   refusals in `tests/run` and `tests/pos` (docs/conformance.md); implicit candidates with
   undetermined type variables (#123).
2. **Macros** (#40, [research 26](docs/research/26-macros-next.md)): the failing
   `tests/run-macros`.
3. **com-lihaoyi toolkit** (#216, [research 31](docs/research/31-lihaoyi-macros.md)): `just
   lib-source NAME` compiles every file of fansi 0.5.1, geny 1.1.1, sourcecode 0.4.4, pprint
   0.9.6, fastparse 3.1.1, mainargs 0.7.8, upickle 4.4.3 (with upickle-core, upickle-implicits,
   ujson and upack) and os-lib 0.11.9-M8, NIR compared with scala-cli's (docs/conformance.md).
   Their `tests/aot` programs pass on our NIR.
4. **Lowering and inlining gaps** ([research 42](docs/research/42-lowering-leftovers-after-1029.md)):
   done.
5. **Scala Native's library through the own frontend** (#168,
   [research 36](docs/research/36-compiling-the-native-stdlib.md), ADR 0042, 0043, 0046): `just
   lib-compile MODULE` lowers each file and compares its NIR with Scala Native's 3.9.0 build of
   it (`just lib-oracle`), reporting files that differ only in the order of var slots (Scala
   Native takes them from a hash set) as `var-order`; results in docs/conformance.md. The TASTy
   of javalib and clib equals dotty's up to shared trees (`just lib-tasty MODULE`), and
   `libs/javalib-tasty-0.5.13.jar` is sbt's (`just javalib-tasty` refuses `VarHandle` accesses, #461). Windows
   is out of scope. Open: the rest of scalalib.
6. **Startup** (#9): decoded definitions and lowered code in the heap snapshot.

Process notes: each batch is reviewed by a subagent before its MR; `just snapshot-diff programs
lower` shows worsened tests, which needs `tmp/dotty/3.9.0-0.5.13/results.tsv` from `just
dotty-build` and `just dotty-report` in every checkout that runs it; its `lib` oracle compares
`just lib-compile all`.

## Decisions

1. **ADR 0001:** code from NIR, types from TASTy.
2. **Frontend:** the own frontend; scala-cli (JVM) compiles what it refuses (ADR 0021).
3. **Scala Native coupling:** stay on the 0.5.x NIR format and port to 0.6 when it ships.
4. **Threads (ADR 0003):** green threads, also backing Java virtual threads; OS threads later.
5. **Platforms:** macOS arm64 and Linux x86-64; GitLab CI tests both on every MR and on main.

## Risks

- **Version churn.** The NIR format changes with Scala Native 0.6. TASTy
  changes with every Scala minor release, but 3.9 is an LTS.
- **Typer scope creep.** The fallback path has to stay cheap so that partial coverage is
  acceptable.
- **OS threads.** The VM runs Java threads as green threads on one OS thread, and native
  executables are single-threaded, until the heap and caches are concurrency-safe.
