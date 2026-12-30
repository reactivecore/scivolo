# Decisions

One decision per file. A missing number is a deleted ADR; a new one takes the next free number.

## VM and runtime

| ADR | Title | Decision | Amended by |
|---|---|---|---|
| [0001](0001-nir-shaped-execution-ir.md) | One NIR-shaped execution IR | Code comes from NIR, types from TASTy | |
| [0002](0002-the-vm-trusts-nir-memory-access.md) | The VM trusts NIR's memory accesses | Accesses by address are unchecked, in few `unsafe` places | |
| [0003](0003-green-threads-first.md) | Green threads in the VM | Java threads are coroutines on one OS thread | 0160 |
| [0004](0004-immix-garbage-collector.md) | Immix for the VM heap | Scala Native's collector, conservative roots | |
| [0005](0005-library-image.md) | Library image and lazy decoding | The libraries are one mapped file, decoded on use | 0024 |
| [0006](0006-tier-up-inlining.md) | Tier-up with speculation and inlining | Hot methods are lowered again with guarded inlining | |
| [0007](0007-classpath-resources-and-services.md) | Resources, services, `Class.forName` | They are found on the classpath at run time | |
| [0008](0008-beyond-scala-native.md) | JDK behaviour where Scala Native falls short | The VM follows the JDK where Scala Native fails | 0009 |
| [0009](0009-library-overlay.md) | The library overlay | Library fixes are Scala sources compiled over the library | |
| [0034](0034-heap-snapshot.md) | Heap snapshot in a fixed region | The initialized heap is written once and mapped at start | |
| [0127](0127-browser-target.md) | Browser target | The REPL runs as WebAssembly, on portable backings | |
| [0150](0150-self-sent-faults-return.md) | Fault handler without stack guards | A self-sent fault returns, others go on to the previous handler | |

## Scripts and REPL

| ADR | Title | Decision | Amended by |
|---|---|---|---|
| [0012](0012-repl-wrapper-objects.md) | REPL inputs as wrapper objects | Each input is an object, as in dotty | |
| [0013](0013-repl-interrupts.md) | Ctrl-C stops the running input | An interrupt counter, checked at safepoints | |
| [0014](0014-repl-value-printing.md) | Values printed by a pprint port | The port is in the overlay | |
| [0016](0016-repl-history-file.md) | Shared history file | The REPL reads and writes Scala's history file | |
| [0018](0018-repl-completion.md) | Completion: dotty's labels, never more | No candidate dotty does not show | |
| [0154](0154-scripts-compile-only-through-scivolo.md) | Scripts compile only through Scivolo | No other compiler; `.sc` wrapped as scala-cli does | |

## Typer and TASTy

| ADR | Title | Decision | Amended by |
|---|---|---|---|
| [0015](0015-subtype-atoms.md) | Atoms of types | Atoms are known, unknown or unmodelled; those of unions cached | |
| [0020](0020-inlining-runs-in-the-typer.md) | Inlining at the end of the typer | The typer hosts the `inlining` phase | |
| [0022](0022-soft-unions.md) | Soft and hard unions | A flag of the union type | |
| [0024](0024-tasty-symbol-tables.md) | TASTy symbol tables in the image | Files are entered from tables, trees decoded on use | |
| [0025](0025-implicit-ranking-refusals.md) | Implicit ranking | Candidates tried once, in dotty's order, one ranking for all kinds | 0151 |
| [0026](0026-type-variable-unification.md) | Type variable unification | Variables bounding each other are unified by level | |
| [0027](0027-opaque-types-owner-on-the-comparer.md) | Opaque types | The comparer knows the owner; the lowering elides aliases | |
| [0057](0057-unique-names-in-typer-order.md) | `$N$` names in typer order | Numbered as the typer meets them | |
| [0065](0065-quote-patterns-as-dotty-typer-trees.md) | Quote patterns as dotty's trees | Encoded by a port of `QuotePatterns.encode` | |
| [0067](0067-tasty-writer-byte-identical.md) | TASTy writer byte-identical | Quotes are pickled as dotty's bytes | |
| [0072](0072-jdk-declarations.md) | JDK declarations | The JDK's members are declared over javalib's TASTy | 0095 |
| [0085](0085-quote-pickler-restores-dotty-tree-shapes.md) | Quote pickler restores tree shapes | `PostTyper`'s shapes are written by the pickler | |
| [0113](0113-components-own-their-state.md) | Components own their state | A bounded computation is a struct with its state | 0114 |
| [0114](0114-scoped-context-state.md) | Scoped context state | It stays a field of the typer, the exception to 0113 | |
| [0116](0116-units-of-several-files.md) | Units of several files | Each file keeps its settings; all refused files are found | |
| [0119](0119-gadt-constraint-as-an-ordering-constraint.md) | GADT constraint | An ordering constraint the comparer narrows | |
| [0126](0126-typer-keeps-capture-sets.md) | Capture sets kept | The typer keeps `@retains` in its types | |
| [0151](0151-can-equal-first-success-in-declaration-order.md) | `CanEqual` searches | First success, in declaration order | |
| [0153](0153-tasty-files-equal-by-meaning.md) | TASTy equal by meaning | Files compared by meaning, quotes byte for byte | |
| [0177](0177-warnings-configured-at-the-end-of-a-run.md) | Warnings configured at the end | `@nowarn`, `-Wconf` and summaries applied once by the driver | |
| [0178](0178-unused-checks-resolve-references-again.md) | Unused checks resolve references again | `-Wunused` walks the typed trees before and after inlining, as dotty's `CheckUnused` | |
| [0181](0181-exhaustivity-checks-only-what-it-models.md) | Exhaustivity checks what it models | A match with a part the space engine lacks is not checked | |
| [0188](0188-reachability-by-spaces-and-types.md) | Reachability by spaces and types | Each case gets a verdict from the spaces and from the types; the stronger wins | |
| [0214](0214-completed-bases-are-remembered-in-the-universe.md) | Completed bases are remembered | The universe holds the classes with completed bases, dropped with its linearizations | |
| [0215](0215-type-computations-are-repeated-after-completing-what-they-read.md) | Reads of definitions not completed yet | The typer completes them and repeats the computation | |

## Lowering and Scala Native

| ADR | Title | Decision | Amended by |
|---|---|---|---|
| [0010](0010-faithful-post-typer-phases.md) | Faithful post-typer phases | dotty's phases are ported one by one | |
| [0011](0011-the-lowering-writes-nir-bytes.md) | The lowering writes NIR bytes | Compared byte for byte with Scala Native's | |
| [0019](0019-value-class-boxes.md) | Value class boxes | No boxed type; the erased value is marked | |
| [0028](0028-native-executables-via-cranelift.md) | Native executables via Cranelift | Exceptions are flags in a pinned thread state | 0160 |
| [0042](0042-compiling-the-native-library.md) | Compiling the native library | The same artifacts as Scala Native's build; C stays C | 0046 |
| [0043](0043-backend-annotations.md) | Backend annotations | A backend's annotations belong to its code generator | |
| [0045](0045-native-intrinsics-in-the-lowering.md) | Native intrinsics | Types are kept beside erasure | |
| [0046](0046-library-oracle-in-scala-3-9.md) | Library oracle in Scala 3.9 | Scala Native's build is run with 3.9.0 | |
| [0071](0071-synthetic-members-before-macros.md) | Synthetic members before inlining | Added to the whole unit before the inlining phase | |
| [0089](0089-scala2-library-traits-initialize-as-their-source.md) | Scala 2 library initialization | Its classes initialize as their source while it is built | |
| [0095](0095-jdk-17-view-of-library-builds.md) | JDK 17 view of library builds | Library builds see the JDK 17 API; extends 0072 | |
| [0122](0122-invalidation-of-the-erasure-memo.md) | Erasure memo | What drops it | |
| [0125](0125-phases-keep-their-walks.md) | Phases keep their walks | No two phases share a tree walk | |
| [0145](0145-library-well-known-symbols-from-its-sources.md) | Well-known symbols of the library | They come from its sources when it is compiled alone | |
| [0155](0155-lambda-lifting-moves-in-steps.md) | Lambda lifting moves in steps | Towards `Constructors` one phase group per MR, behind the oracle | |
| [0158](0158-file-groups-in-processes.md) | File groups in processes | Each process writes one group's output, the other files' bodies `???` | |
| [0159](0159-stackalloc-memory-from-the-collector.md) | `stackalloc` memory of executables | Arrays from the collector, kept alive by a frame slot | |
| [0160](0160-threads-in-executables.md) | Threads in executables | OS threads by default on Scala Native's multithreaded runtime | |
| [0163](0163-nir-optimizer-of-release-builds.md) | NIR optimizer of release builds | A first translation finds the closed world, the second inlines with it | |
| [0164](0164-exceptions-stay-flags-in-release-builds.md) | Exceptions stay flags in release builds | Measured: unwinding with tables would save 5 % at most | |
| [0196](0196-java-release-on-native-by-a-table.md) | `-java-output-version` without a JDK | A table hides the API newer than the release | |
| [0209](0209-compiler-programs-allocate-with-mimalloc.md) | mimalloc in the compiler programs | Rust's allocator of `scivolo-jvm`, `-lower` and `-js`; C's `malloc` stays | |
| [0216](0216-one-universe-per-process.md) | One universe per process | Parallel compilation runs in processes; threads only write files | |

## Macros

| ADR | Title | Decision | Amended by |
|---|---|---|---|
| [0023](0023-intrinsic-macro-expansions.md) | Intrinsic expansions | Only what dotc expands as an intrinsic (`s`, `raw`, `f`) | 0029 |
| [0029](0029-macros-run-in-the-vm.md) | Macros run in the VM | Quotes are handles to the typer's trees | 0130 |
| [0112](0112-jvm-macros-from-a-scala-native-build.md) | JVM macros from a Scala Native build | Macro groups are built for Scala Native | 0130 |
| [0130](0130-macro-implementations-lowered-from-tasty.md) | Macros lowered from TASTy | Implementations without NIR are lowered from TASTy | 0149 |
| [0149](0149-nested-macro-runs-while-the-vm-is-idle.md) | Nested macro runs | Macro calls in such an implementation run while the VM is idle | |
| [0152](0152-quirks-for-libraries-relying-on-compiler-internals.md) | Quirks | Switchable compatibility for libraries using compiler internals | |
| [0156](0156-macro-runs-park-in-implicit-searches.md) | Implicit searches of macros | The run parks in a search; reruns where it cannot park | |
| [0193](0193-quoted-local-classes-follow-dotty-3-10.md) | Quoted local classes | Members spliced as in dotty 3.10; clashes in expansions refused (E120) | |

## JVM

| ADR | Title | Decision | Amended by |
|---|---|---|---|
| [0101](0101-jvm-backend-crates.md) | JVM backend crates | Own crates behind a `Backend` switch | 0106, 0107 |
| [0105](0105-jvm-tasty-from-the-typer.md) | JVM TASTy | Written from the typer's trees before inlining | |
| [0106](0106-jvm-jdk-classes-from-jimage-or-ct-sym.md) | JDK classes | Read from the run-time image or ct.sym | |
| [0107](0107-jvm-jdk-classes-javalib-lacks-from-class-files.md) | What javalib lacks | Entered from class files | 0118, 0124, 0128 |
| [0110](0110-jvm-library-compile-compares-javap-text.md) | Library comparison | javap text per class against dotty's unoptimized output | |
| [0118](0118-jvm-mixin-forwarders-of-jdk-members.md) | Mixin forwarders of JDK members | They follow the JDK's class files | |
| [0120](0120-jvm-constant-pool-laid-out-when-written.md) | Constant pool | Laid out when the class file is written | |
| [0123](0123-jvm-library-jar-as-scala3-lays-it-out.md) | JVM library jar | Takes from Scala 2.13 what scala3's build takes | |
| [0124](0124-java-sources-entered-as-class-files.md) | Java sources | Entered as the class files javac would write | |
| [0128](0128-scala2-pickles-read-eagerly-refusing-by-member.md) | Scala 2 pickles | Read eagerly, refused by member | |
| [0146](0146-jvm-compiles-read-no-scala-native-jar.md) | No Scala Native jar | A JVM compile reads none, but for macro calls | |

## Scala.js and sbt

| ADR | Title | Decision | Amended by |
|---|---|---|---|
| [0129](0129-scalajs-backend-crates.md) | Scala.js backend crates | Own crates, linked by the official linker first | |
| [0131](0131-js-interop-checks-as-compile-errors.md) | JS interop checks | A lowering phase that reports compile errors | |
| [0132](0132-sbt-through-a-zinc-bridge.md) | sbt through a Zinc bridge | The plugin replaces the compiler with its own bridge | 0148 |
| [0148](0148-zinc-api-as-hashes-in-a-synthetic-classlike.md) | Zinc API as hashes | Carried in a synthetic `ClassLike` | |
| [0157](0157-semanticdb-from-typed-trees.md) | SemanticDB | Extracted from the typed trees by a typer component, hand-coded protobuf | |
| [0161](0161-sbt-native-link-through-sbt-scala-native.md) | Native link in sbt | scivolo-aot replaces sbt-scala-native's `nativeLink`; the plugin depends on it | |
| [0162](0162-sbt-native-compile-without-scala-natives-plugin.md) | Native compile in sbt | scivolo-aot, Scala Native's compiler plugin removed | |
