# Scripts

How `scivolo FILE` compiles and caches a script; the short form is in the README.

## Running

- `scivolo FILE.sc` or `scivolo [--main CLASS] [-O OPT]... FILE.scala`, also as a
  `#!/usr/bin/env scivolo` shebang.
- `-O`/`--scala-opt` passes a Scala compiler option, as `//> using options` in the script does.
- `--dep COORDINATE` adds a library and its transitive dependencies, fetched by `scivolo-fetch`
  (`SCIVOLO_FETCH`, else beside `scivolo`, else on PATH):
  - `group::artifact::version` and `group::artifact:version` select the Scala Native 0.5 /
    Scala 3 artifact (`_native0.5_3`); in `scivolo-jvm` the JVM one (`_3`), in `scivolo-js` the
    Scala.js 1 one (`_sjs1_3`);
  - Maven coordinates such as `io.circe:circe-parser_native0.5_3:0.14.10` are taken as named;
  - the interpreter's Scala standard library and Scala Native runtime versions stay, in
    `scivolo-js` its Scala.js libraries;
  - in the REPL, dependencies remain after `:reset`.
- `--repository URL` adds a Maven repository, as `//> using repository` does.

## Libraries

`scivolo-fetch` resolves as `coursier fetch` does:

- Repositories: Maven Central, or those `SCIVOLO_FETCH_REPOSITORIES` lists (separated by `|` or
  blanks); then `--repository` and `//> using repository`, in order. A repository is:
  - an `http(s)://` URL, which may hold `user:password@`;
  - a directory, relative to the working directory for `--repository` and to the script's for
    the directive;
  - `central` or `m2Local` (`~/.m2/repository`).
- Credentials: `SCIVOLO_FETCH_CREDENTIALS`, either lines `host(realm) user:password` or a file;
  else `credentials.properties` in scivolo's configuration directory (`~/.config/scivolo`,
  `~/Library/Application Support/scivolo` on macOS), in Coursier's format
  (`PREFIX.host`, `.username`, `.password`, `.realm`, `.https-only`, `.auto`). They are sent over
  https, and over http unless `https-only`.
- Proxies: `https_proxy`, `http_proxy`, `ALL_PROXY` (also SOCKS) and `NO_PROXY`, as curl.
- Cache: `SCIVOLO_MAVEN_CACHE`, else `maven` in scivolo's cache directory.
- Output: one file per line, or one class path with `--classpath`; `--sources` adds the
  `-sources.jar`s, after all other files, and `--default=false` leaves out the modules' own files.
- Not supported: Ivy repositories (`ivy2Local`), `-SNAPSHOT` versions from remote repositories,
  and named repositories other than `central` and `m2Local` (`jitpack`, `sonatype:…`).
- The list of jars of a set of fixed versions is kept; a later run with the same `--dep`s and
  repositories reads no POM.

## Compiling

- The first run compiles the file and prints its warnings on stderr. A file with errors, or with
  a construct, option or directive not supported, ends with the message and exit code 1.
- `//> using` directives before the code:
  - `scala 3.9.0` (or `3.9`, or `3`, which means 3.9); other versions are refused;
  - `option`, `options` and their scala-cli aliases;
  - `dep`, `deps`, `dependency`, `dependencies`, `lib`, `libs`;
  - `repository`, `repositories`;
  - `nativeLinking`, options for the linker of `scivolo-aot`, ignored by `scivolo`;
  - `nativeMode`, the build mode of `scivolo-aot`, refused by `scivolo`, whose link-time values
    are those of a release build;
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
