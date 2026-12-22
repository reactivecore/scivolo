# sbt plugin

How to add it: [README](../README.md#sbt).

## Which projects Scivolo compiles

- Main and test sources of every Scala 3.9.x project of the build; no `enablePlugins` needed.
- These projects keep their own compiler:
  - projects on another Scala version;
  - projects with a compiler plugin, other than Scala Native's own;
  - projects with `disablePlugins(ScivoloPlugin)`.

| Project | Needs | Compiled by |
|---|---|---|
| Scala (JVM) | | `scivolo-jvm` |
| Scala.js | sbt-scalajs 1.22 or later | `scivolo-js` |
| Scala Native | sbt-scala-native 0.5.13 | `scivolo-aot`, which also links |

## Settings

```scala
// build.sbt
ThisBuild / scivoloVersion := "0.3.3"
// or a local installation: ThisBuild / scivoloHome := Some(file("/opt/scivolo"))
ThisBuild / scivoloThreads := 8
ThisBuild / scivoloProcesses := 4
```

- `scivoloHome`, also from the environment's `SCIVOLO_HOME`, wins over `scivoloVersion`; nothing is
  downloaded then.
- `scivoloThreads` does not change the output.
- `scivoloProcesses` is experimental and has no effect on Scala Native projects.

## Download

- From the [GitHub releases](https://github.com/reactivecore/scivolo/releases), once per version, for
  macos-arm64, linux-x86_64 and linux-arm64. On other machines the compile fails.
- Into `dist/` of Scivolo's cache directory: `SCIVOLO_CACHE`, else `scivolo` in `XDG_CACHE_HOME`,
  `~/Library/Caches` (macOS) or `~/.cache`.

## Incremental compilation and SemanticDB

- Zinc compiles incrementally. Another Scivolo version compiles everything anew.
- `semanticdbEnabled := true` writes dotty's SemanticDB files, for scalafix and Metals
  ([differences](conformance.md#semanticdb)).

## Scala Native

- `run`, `test`, `nativeLink`, `nativeLinkReleaseFast` and `nativeLinkReleaseFull` link with
  `scivolo-aot`; an unchanged link is skipped.
- Projects that keep dotty because of another compiler plugin are linked so too;
  `disablePlugins(ScivoloPlugin)` keeps Scala Native's linker.
- Of `nativeConfig`, these are used: `mode`, `baseName`, `linkingOptions`, `multithreading` and the heap sizes and
  ratios of `garbageCollectorConfig`. A setting `scivolo-aot` does not support (another GC, LTO, the
  collector's log level, …) fails the link; one only for Scala Native's own toolchain (clang, its
  optimizer) is ignored.
- `embedResources` is ignored: every resource of the class path is embedded.
- Refused: Java sources, and the options `forceStrictFinalFields` and
  `genStaticForwardersForNonTopLevelObjects` of Scala Native's compiler plugin.

## Unreleased versions

- `just sbt-plugin-publish-local` publishes the plugin of a checkout to the local Ivy repository, as
  `<version>-SNAPSHOT` outside a release tag.
- A snapshot has no release to download: set `scivoloHome`, `SCIVOLO_HOME` or `scivoloVersion`.
