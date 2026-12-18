# ADR 0162 — sbt compiles Scala Native projects with scivolo-aot, without Scala Native's compiler plugin

Status: accepted · Date: 2026-12-18 (#1078)

## Context
sbt-scala-native compiles a Native project with dotty and its compiler plugin `nscplugin`: a
`libraryDependencies` entry in sbt's `plugin` configuration, which sbt turns into `-Xplugin:`, and
the option `-P:scalanative:positionRelativizationPaths:…` of `compile`. Scivolo's sbt plugin keeps
a project with a compiler plugin on its own compiler (ADR 0132). `scivolo-aot -d` writes the NIR
and TASTy files of sources and the report the bridge reads for Zinc. The compile classpath holds
Scala Native's runtime libraries, which `scivolo-aot` brings itself (ADR 0161).

## Decision
- In a Scala 3.9 project of sbt-scala-native without another compiler plugin, the plugin leaves
  `nscplugin` out of the dependencies sbt resolves (`allDependencies`, which sees the build's own
  compiler plugins) and the `-P:scalanative:` options that change only positions
  (`positionRelativizationPaths`, `mapSourceURI`) out of `compile`'s options; the project is then
  compiled by Scivolo, the bridge running `scivolo-aot` under the plugin's option
  `--scivolo-native`.
- Under `--scivolo-native` the bridge, which sees the options however late they were added, drops
  those position options too and refuses the other `-P:scalanative:` options
  (`forceStrictFinalFields`, `genStaticForwardersForNonTopLevelObjects`), which change the NIR.
- The plugin names the runtime libraries of the compile classpath to the bridge
  (`--scivolo-provided=`), which leaves them out, by the rule the link uses: another Scala Native
  version is refused.
- A project with another compiler plugin, also Scala Native's JUnit plugin, keeps dotty and
  `nscplugin`. Java sources of a Native project are refused; `scivoloProcesses` does not apply.

Alternatives: keeping `nscplugin` in the dependencies and ignoring it in the bridge (resolved for
nothing, `-Xplugin` left in the options sbt shows); removing it from `libraryDependencies` (a
setting there sees no compiler plugin the build or a later auto plugin adds); the
bridge or `scivolo-aot` recognizing the runtime jars by name (a second copy of the link's rule and
its version check).

## Consequences
- A Native project's class directory holds NIR and TASTy files only; Zinc tracks them as the
  products of their sources, a `dependsOn` project compiles against them.
- `disablePlugins(ScivoloPlugin)` brings back dotty, `nscplugin` and Scala Native's linker.
