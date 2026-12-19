# ADR 0163 — The NIR optimizer of release builds

Status: accepted · Date: 2026-12-18

## Context
Executables were compiled method by method (ADR 0028), with Cranelift optimizing inside each: calls
of one-line methods, virtual calls with one target and boxing stayed as written (#1105). Scala Native
optimizes release builds with Interflow, on NIR, and then with LLVM. Functions are translated while
the translation finds out what the program reaches, so no method is compiled with the whole program
known.

## Decision
- **Release modes only:** `release-fast`, `release-size` and `release-full` run the optimizer; a debug
  build compiles as before.
- **On NIR, before the translation:** `crates/aot/src/optimize/` rewrites the body of a method; code
  generation is the same for all modes.
- **Two translations:** a release build translates the program twice. The first compiles nothing; what
  it reaches is the closed world: the classes with instances and so the targets of each virtual call.
  The second translates the optimized bodies, reaches less, and is refused should it find a class with
  instances the first did not.
- **Callees first:** a method is inlined with its optimized body, whose calls are looked at again with
  the types of the arguments, so a closure's `apply` becomes direct where the closure is created.
- **Interflow's rules for what is inlined**, with its limits; unlike there also methods with exception
  handlers, as exceptions are a flag here and a handler moves with its instructions.
- **Interface calls by slot:** each method called through an interface has a slot that no class which
  can receive the call uses for another one, so a call is three loads. A receiver type the first
  translation did not see takes the search of debug builds. A receiver that is not of its static type,
  e.g. an element of an array cast to another element type, is undefined, as in Scala Native.
- **Constant modules:** a module without fields whose optimized constructor only returns is data of the
  executable, as in Scala Native.
- **Early modules:** a module whose constructor only allocates and fills objects of its own is constructed
  at the start of `main`, used or not, so that its uses are one load.
- **Trait tests by bits:** a table has a bit for each class and trait tested for (debug builds too).
- **Objects a method creates:** a field that one instruction of the program stores, in a constructor of
  its class, is settled: after that store, a load is the value stored. An object that does not leave the
  method is not created, its fields are variables. What this makes known is inlined in further rounds.
- **Blocks with one way in:** a branch on a constant is a jump, a block nothing leads to is left out, and what
  all ways into a block pass for a parameter stands for it, so that facts reach beyond a decided branch.
- **Conditions of several parts:** where a block only branches on a value it is passed, as after `a && b`, each
  way into it branches itself.
- **Type tests with a known result:** a test that all classes with instances of the value's static type pass, or
  none, is decided, with what only the other result reaches.
- **Functions start at multiples of 32 bytes**, but with `release-size`: else the time of a hot loop varies by a
  tenth with the code before it.
- **Stack slots of inlined methods:** a `stackalloc` of one number or address that runs once per call becomes
  a slot of the caller, cleared where the method would allocate it. With larger ones a method is not inlined.
- **Null receivers still throw:** a lookup whose method is known keeps the null check, also where Scala
  Native leaves it out (`docs/upstream-bugs.md` 94), unless the receiver is known not to be null: an object
  or box made here, `this`, or one checked before in the block.
- **Choices without a jump:** a conditional whose sides only compute, without an effect or a failure, the parameters of
  one later block becomes a choice between their values, up to two parameters and
  four operations, inner conditionals and jumps between.
- **Small objects without a call:** compiled code takes up to 64 bytes from the thread's block of the collector and
  marks the object itself; with no room left it calls the collector.
- **Stack traces:** the frame of an inlined method is missing, as in Scala Native's release builds; its
  instructions have the line of the call. Constructors of throwables are not inlined, as a trace
  starts after them.

## Alternatives
- Cranelift's own inliner: works on translated functions, after virtual calls have become loads, so it
  inlines no call that was virtual.
- A reachability analysis of its own before the translation, as Scala Native's linker: a second
  definition of what each operation reaches, to keep equal to the translation's.
- The interpreter's inliner (ADR 0006): tied to the VM's definitions and its run-time call targets,
  inlines before the callee is optimized, and has no closed world.
- Scala Native's hash table of traits for interface calls: five loads and, for some traits, a probe
  loop; needed there as separately compiled code has no slots, but not with the closed world.
- A port of Interflow: evaluates each method symbolically, about 5000 lines; its allocation removal is
  a pass here.
- Interflow's specialization (copies of methods for the exact classes of their arguments) and its class
  tests before calls with two to four targets: tried as passes, measured at most 1 % fewer cycles in the
  benchmarks of #1105 and 2 % larger executables.

## Consequences
- A release build translates the program twice, but compiles about half of the functions.
- A pass may rely on the closed world; one that makes code reach a class with instances the first
  translation did not find is refused at build time.
