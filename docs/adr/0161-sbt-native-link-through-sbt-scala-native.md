# ADR 0161 — sbt links Scala Native projects with scivolo-aot through sbt-scala-native's keys

Status: accepted · Date: 2026-12-18 (#1078)

## Context
sbt-scala-native links a Native project's executables in `nativeLink`, which `run` and `test`
read (the test executable's main is Scala Native's `TestMain`), from its `nativeConfig`. Scivolo's
sbt plugin (ADR 0132) should link them with `scivolo-aot`, whose runtime libraries are Scala
Native 0.5.13's. The plugin needs sbt-scala-native's keys and its `NativeConfig` type, and its
settings must come after sbt-scala-native's.

## Decision
- sbt-scivolo depends on sbt-scala-native 0.5.13. An auto plugin that requires
  `ScalaNativePlugin` and `ScivoloPlugin` replaces `nativeLink`, `nativeLinkReleaseFast` and
  `nativeLinkReleaseFull` of `Compile` and `Test` of the Scala 3.9 projects, so that Scala Native's
  linker never links NIR scivolo-aot wrote; `disablePlugins(ScivoloPlugin)` keeps Scala Native's
  linker.
- A project on another Scala Native version is refused, as is a `nativeConfig` setting that
  changes the program and that `scivolo-aot` does not honour (GC, LTO, a collector setting its
  prebuilt runtime has built in, …) where it is not the default. Settings of Scala Native's own
  toolchain (clang, optimizer) are left out. The `mode`, which also sets the link-time values
  `debugMode` and `releaseMode`, becomes `scivolo-aot`'s `--mode`. The collector's heap sizes and
  ratios, resolved by Scala Native's own `GarbageCollectorConfig.Settings.resolve`
  (`private[scalanative]`, reached from a class in its package), become `scivolo-aot`'s `--gc-*`
  options.
- An unchanged link is skipped: in sbt 1 by a stamp of the classpath, the command and the
  distribution; in sbt 2 by sbt's task cache alone, which keeps the executable.

Alternatives: keys declared by name and `NativeConfig` read by reflection (no compile-time check;
no settings order without `requires`; `nativeLink`'s type differs between sbt 1 and 2); a separate
`sbt-scivolo-native` artifact (an extra line in every Native build, unlike JVM and Scala.js
projects, which the plugin takes over without one).

## Consequences
- Every build with sbt-scivolo loads sbt-scala-native's classes, JVM-only builds too, and its
  `autoImport` names are in scope in their `.sbt` files; an older sbt-scala-native 0.5 of the build
  is evicted to 0.5.13, a newer one is refused at link time, and a build on Scala Native 0.4
  cannot use sbt-scivolo.
- A Scivolo update moves the pinned version together with the runtime libraries, and checks that
  the private `Settings.resolve` it calls is unchanged.
