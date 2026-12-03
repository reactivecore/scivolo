# Scripts

How `scivolo FILE` compiles and caches a script; the short form is in the README.

## Running

- `scivolo FILE.sc` or `scivolo [--main CLASS] [-O OPT]... FILE.scala`, also as a
  `#!/usr/bin/env scivolo` shebang.
- `-O`/`--scala-opt` passes a Scala compiler option, as `//> using options` in the script does.
- `--dep COORDINATE` adds a library and its transitive dependencies through Coursier's cache
  (`coursier` or `cs` on PATH, or `SCIVOLO_COURSIER`):
  - `group::artifact::version` and `group::artifact:version` select the Scala Native 0.5 /
    Scala 3 artifact;
  - Maven coordinates such as `io.circe:circe-parser_native0.5_3:0.14.10` are taken as named;
  - the interpreter's Scala standard library and Scala Native runtime versions stay;
  - in the REPL, dependencies remain after `:reset`.

## Compiling

- The first run compiles the file and prints its warnings on stderr. A file with errors, or with
  a construct, option or directive not supported, ends with the message and exit code 1.
- `//> using` directives before the code:
  - `scala 3.9.0` (or `3.9`, or `3`, which means 3.9); other versions are refused;
  - `option`, `options` and their scala-cli aliases;
  - `dep`, `deps`, `dependency`, `dependencies`, `lib`, `libs`;
  - any other is refused by its name; one after the code is ignored, as scala-cli does.
- Compiler options: those of `scivolo-jvm` but `-java-output-version`. Warnings fail the script
  under `-Werror` (`-Xfatal-warnings`) and under a `-Wconf` rule that makes any warning an error.

## `.sc` files

- A `.sc` file holds statements and definitions. As with scala-cli, the file `my-script.sc` becomes
  the body of class `my-script$_`, created by the `main` method of object `my-script_sc`;
  `args` holds the arguments, `scriptPath` the path given.
- So `@main` methods, package clauses, value classes and top-level macros are errors, and a `val`
  used before its definition has its default value.
- Messages and stack traces show the file's own lines, as do macros that read positions.

## Cache

- The NIR goes to `SCIVOLO_CACHE`/`scripts`, keyed by the file's path and content, the `-O`
  options and the `scivolo` build; later runs compile nothing.
- Compiled scripts and library images unused for 30 days are removed when the next one is built,
  compiled scripts at most hourly.

## Diagnostics

- Exceptions carry stack traces with file and line from the interpreter's frames.
- `SCIVOLO_TRACE=1` traces exceptions, `SCIVOLO_PROFILE=1` counts calls, `SCIVOLO_TIMEOUT=N`
  stops a run after N seconds, compiling the script included.
