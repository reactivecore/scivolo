# Acknowledgements

Projects, papers and posts whose code or ideas this project took: what we actually use or plan
to use.

## Code we ship

A file with code translated from one of these projects names its upstream files in its
license notice, the first lines of the file; [NOTICE](NOTICE) carries the projects'
attributions.

### [Scala 3 compiler (dotty)](https://github.com/scala/scala3) 3.9.0

Apache-2.0. The compiler, scala3-repl and tasty-core, translated to Rust in `crates/syntax`,
`crates/typer`, `crates/tasty`, `crates/lower`, `crates/repl`, `crates/macros` and
`crates/vm`; its JVM backend in `crates/jvm` and `crates/classfile`; `overlay/src/scala/quoted/runtime/impl` follows `QuotesImpl`.

### [Scala 2 standard library](https://github.com/scala/scala) 2.13

Apache-2.0. The iteration order of the immutable `HashMap` and the hashes it orders by
(`MurmurHash3`), translated to Rust in `crates/js`.

### [Scala Native](https://github.com/scala-native/scala-native) 0.5.13

Apache-2.0, `native/LICENSE-scala-native.md`; JSR-166 public domain.

- Runtime: `native/` holds the C runtime of nativelib, javalib, posixlib and clib with the
  Immix collector, copied as is; a changed file says so in its first line. `overlay/src/java`
  patches javalib classes.
- Compiler and NIR: nscplugin and `nir` translated to Rust in `crates/lower`, `crates/nir`,
  `crates/tasty` and `crates/vm`.
- Precompiled libraries: scalalib, javalib, nativelib, auxlib, posixlib and clib as NIR,
  executed by the VM (fetched, not vendored).

### [Scala.js](https://github.com/scala-js/scala-js) 1.22.0 and 1.23.0

Apache-2.0. Its IR library (`org.scalajs.ir`: names, types, trees, serializer and hasher) of
1.22.0, translated to Rust in `crates/sjsir`. Its libraries of 1.23.0, shipped unchanged in the
distribution's `lib/scala`; its linker, which `scivolo-js --link` runs.

### [scala-js-cli](https://github.com/VirtusLab/scala-js-cli) 1.23.0 by VirtusLab

BSD-3-Clause, `licenses/scala-js-cli.txt`. `scala-js-ld`, the Scala.js linker as a native
executable, shipped unchanged in the distribution's `lib/`; `scivolo-js --link` calls it as
scala-cli's `ScalaJsLinker` does.

### [JLine](https://github.com/jline/jline3) 4.0.14

BSD-3-Clause, `licenses/jline.txt`. The REPL's history file and completion matchers, in
`crates/scivolo` and `crates/repl`.

### [PPrint](https://github.com/com-lihaoyi/PPrint) by Li Haoyi, as vendored by dotty 3.9.0

MIT, `licenses/pprint.txt`. The REPL's value printer in `overlay/src/scivolo/repl`, without
colors (fansi).

### [Coursier](https://github.com/coursier/coursier) 2.1.26 and [coursier/versions](https://github.com/coursier/versions) 0.6.1

Apache-2.0. The POM reader, dependency resolution and version order of `scivolo-fetch`, in
`crates/fetch`.

### [mimalloc](https://github.com/microsoft/mimalloc) 3.7 by Daan Leijen, Microsoft

MIT, `licenses/mimalloc.txt`. The allocator of `scivolo-jvm`, `scivolo-lower` and `scivolo-js`,
used through its crate `mimalloc`, created by Octavian Oncescu at
[purpleprotocol](https://github.com/purpleprotocol/mimalloc_rust)
([ADR 0209](docs/adr/0209-compiler-programs-allocate-with-mimalloc.md)).

## Designs we follow

- **Scala Native NIR and its lowering** (`nir/`, `tools/.../codegen/Lower.scala`,
  `RuntimeTypeInformation.scala`, `Generate.scala`): the execution IR, the object and array
  layout, RTTI, name mangling, module initialization, and the linker symbols the runtime expects.
  See [ADR 0001](docs/adr/0001-nir-shaped-execution-ir.md). Its `ResourceEmbedder` gives the
  files left out of classpath resources ([ADR 0007](docs/adr/0007-classpath-resources-and-services.md)).
- **Immix**, S. M. Blackburn and K. S. McKinley, "Immix: A Mark-Region Garbage Collector with
  Space Efficiency, Fast Collection, and Mutator Performance", PLDI 2008; used through Scala
  Native's implementation ([ADR 0004](docs/adr/0004-immix-garbage-collector.md)).
- **sjsir-interpreter** by Sébastien Doeraene ([sjrd/sjsir-interpreter](https://github.com/sjrd/sjsir-interpreter)):
  compiling a typed Scala IR to closures/lowered instructions instead of walking trees.
- **Neil Mitchell, "Writing a fast interpreter"**
  ([blog](http://neilmitchell.blogspot.com/2020/04/writing-fast-interpreter.html)): closure
  compilation and resolving variables to slots ahead of execution.
- **CPython 3.11's specializing adaptive interpreter**
  ([What's new](https://docs.python.org/3/whatsnew/3.11.html)): per-site inline caches and
  specialization, behind our call-site cells and superinstructions
  ([docs/performance.md](docs/performance.md)).
- **GraalVM Native Image substitutions** (`@TargetClass`, `@Substitute`, `@Alias`): replacing
  library methods member by member from separately compiled classes, behind the library
  overlay ([ADR 0009](docs/adr/0009-library-overlay.md)).
- **HotSpot's tiered compilation and guarded inlining** (profile-driven inlining of
  monomorphic call sites behind a class check): our tier-up
  ([ADR 0006](docs/adr/0006-tier-up-inlining.md)).
- **curl's proxy variables** ([curl manual](https://curl.se/docs/manpage.html#ENVIRONMENT)):
  how `scivolo-fetch` picks a proxy from `https_proxy`, `http_proxy`, `ALL_PROXY` and
  `NO_PROXY`; its cache layout is Coursier's.
- **scalino** ([coreyoconnor](https://github.com/coreyoconnor/scalino),
  [lolgab](https://github.com/lolgab/scalino)): evidence that dotc runs without a JVM and that
  macros can be interpreted from TASTy; its patched `quoted/Interpreter` is the reference for
  phase 4.
- **tasty-query** ([scalacenter/tasty-query](https://github.com/scalacenter/tasty-query)): the
  model of symbols and types loaded lazily from TASTy (phase 3).
- **ASM** ([asm.ow2.io](https://asm.ow2.io/)), BSD-3-Clause: stack map frames by a dataflow over
  the bytecode with verifier types, and unreachable code replaced by `nop`s and `athrow`
  (`MethodWriter.computeAllFrames`, `Frame`), behind `crates/classfile/src/frames/`; the order
  of constant-pool entries and attributes (`SymbolTable`, `ClassWriter.toByteArray`), behind
  `crates/classfile/src/layout/`.
- **OpenJDK's jimage** ([openjdk/jdk](https://github.com/openjdk/jdk)): the layout of the
  run-time image `lib/modules` (`BasicImageReader`, `ImageLocation`), read by
  `crates/classfile/src/read/jimage.rs` ([ADR 0106](docs/adr/0106-jvm-jdk-classes-from-jimage-or-ct-sym.md)).
- **dotty's sbt bridge** (`scala3-sbt-bridge`) and **Zinc** ([sbt/zinc](https://github.com/sbt/zinc)),
  Apache-2.0: how a compiler bridge hands sources, options, problems and products to Zinc,
  followed by `sbt-plugin/bridge` ([ADR 0132](docs/adr/0132-sbt-through-a-zinc-bridge.md)).

- **Cranelift** ([cranelift.dev](https://cranelift.dev/)), Apache-2.0 with LLVM exception: the
  code generator of `scivolo-aot` (`crates/aot`), used as a library
  ([ADR 0028](docs/adr/0028-native-executables-via-cranelift.md)); Scala Native's `Lower.scala`
  and `Generate.scala` give the semantics it lowers NIR to.

- **Go's scheduler** hands a goroutine's blocking system call to another OS thread; our green
  threads do the same for `blocking` externs (ADR 0003). **corosensei**
  ([crate](https://docs.rs/corosensei)) provides the stackful coroutines.

- **Boehm GC's stack clearing** ([bdwgc](https://github.com/bdwgc/bdwgc), `GC_clear_stack`):
  a collection zeroes the dead native stack below it through frames of its own, so stale words
  do not reach the conservative scan in frames pushed later (`native/scivolo/gc_glue.c`).

## Ideas on the roadmap

- **Heap snapshots / prebuilt images:** Dart snapshots
  ([wiki](https://github.com/dart-lang/sdk/wiki/Snapshots)), Julia system images
  ([PackageCompiler.jl](https://julialang.github.io/PackageCompiler.jl/stable/sysimages.html)),
  the GraalVM Native Image heap, Emacs' portable dumper (`src/pdumper.h`).
- **Baseline JIT:** Cranelift ([cranelift.dev](https://cranelift.dev/)) and Wasmtime's Winch
  baseline compiler ([README](https://github.com/bytecodealliance/wasmtime/blob/main/winch/README.md)).
- **Alternative collectors:** MMTk ([mmtk-core](https://github.com/mmtk/mmtk-core)) and Boehm GC
  ([bdwgc](https://github.com/bdwgc/bdwgc)) as fallbacks named in ADR 0004.

## Tests and references

- Scala Native's unit tests (`unit-tests/`, JUnit runtime and test interface): our conformance
  suite ([docs/conformance.md](docs/conformance.md)).
- dotty's `tests/run` and scala/scala's `test/junit`: run in the same suite.
- scala3-repl 3.9.0's `ReplDriver.completions` and `interactive/Completion`: the answers of
  `tests/repl-completion` and the algorithm to port (ADR 0018), with
  [JLine](https://github.com/jline/jline3) 4.0.14's `CompletionMatcherImpl` (BSD-3), the word
  filter applied to them.
- Rust style: Reactive Core's `rcui` project (`CLAUDE.md`).
