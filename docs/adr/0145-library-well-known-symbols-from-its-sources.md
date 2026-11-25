# ADR 0145 — The library's well-known symbols come from its sources when it is compiled alone

Status: accepted · Date: 2026-11-25

## Context
`Defn` holds the well-known symbols. `Predef`, `Unit` and `AnyVal` are looked up in the library's
TASTy when a typer is created, before the namer enters any source. Compiling the library's
sources therefore needed the published library jar: its TASTy gave these symbols, and a
definition of the unit then replaced each of them (`unenter_classpath_members`,
`replace_well_known`). scala3's own build types the library with no library on the classpath
(`autoScalaLibrary := false`, `-sourcepath`). There, `Definitions` resolves each symbol at its
first use (`requiredClass`, `requiredModule` through `staticRef`). The sourcepath's top-level
classes are entered before typing with a `SourcefileLoader`, and the namer's definitions take
their place.

## Decision
- `scivolo-jvm --scalalib` reads no Scala library jar. The universe compiles the library
  (`set_compiles_scala_library`) and has no same-run jar. A partial library build passes the
  rest of the library as its first `--cp` jar, which is then the same-run jar.
- **Stand-ins.** When the universe compiles the library and the library lacks one of `Predef`,
  `Unit` or `AnyVal`, `enter_library_defn` enters a symbol without TASTy for it
  (`well_known_member`). The stand-in is also recorded in the universe. It plays the role of
  dotty's `SourcefileLoader` stub.
- **Replacement.** The namer removes a stand-in as it removes a TASTy member of the same name, and
  the unit's definition replaces it through the existing path: `Defn`, the universe's copy and
  the root imports. A tree that still refers to it is refused (`check_well_known_uses`).
- **Missing definitions.** A stand-in still entered after the namer has run (the sources lack
  `scala.Predef`) refuses the unit as "scala.Predef missing from the library".
- The symbols resolved on first use (`Array`, `main`, `CommandLineParser`, `Throwable`) and those
  looked up by full name need no stand-in. They are looked up after the namer has entered the
  sources.
- **Not taken:**
  - making every `Defn` field lazy, which means 44 direct uses and a `&mut Universe` at each;
  - running the namer before `Typer::new` resolves `Defn`, because the root imports are built
    before indexing;
  - keeping the published jar's TASTy as a scaffold for the library build, which is not a
    bootstrap.

## Consequences
- The bootstrap's library stage reads no Scala jar. Its classes and TASTy are byte-identical to
  those typed against the published TASTy.
- Scala Native's `javalib` TASTy and the JDK declarations, the JDK API the typer sees, are still
  read on the JVM (ADR 0072, 0107); so are `nativelib`'s, `clib`'s and `posixlib`'s, the API of
  `scala.scalanative`, without which the library is refused.
