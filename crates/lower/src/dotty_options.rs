// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/config/ScalaSettings.scala
//! The names of dotty's compiler options.

/// The names of dotty's options, each given with one hyphen or two (`Setting.allFullNames`).
#[rustfmt::skip]
const NAMES: &[&str] = &[
    // AllScalaSettings
    "semanticdb-target", "semanticdb-text", "source", "uniqid", "rewrite", "from-tasty", "new-syntax",
    "old-syntax", "indent", "no-indent", "print-tasty", "print-lines",
    "scalajs-genStaticForwardersForNonTopLevelObjects", "scalajs-mapSourceURI", "project-url", "Xwiki-syntax",
    // CommonScalaSettings
    "bootclasspath", "extdirs", "javabootclasspath", "javaextdirs", "sourcepath", "sourceroot", "classpath",
    "d", "color", "verbose", "version", "help", "pagewidth", "nowarn", "java-output-version", "deprecation",
    "feature", "explain", "explain-types", "explain-cyclic", "unchecked", "language", "experimental",
    "preview", "coverage-out", "coverage-exclude-classlikes", "coverage-exclude-files", "encoding", "scalajs",
    "repl-init-script", "repl-quit-after-init", "Yusejavacp",
    // PluginSettings
    "Xplugin", "Xplugin-disable", "Xplugin-require", "Xplugin-list", "Xpluginsdir", "P",
    // VerboseSettings
    "V", "Vprint", "Vphases", "Vprofile", "Vprofile-sorted-by", "Vprofile-details", "Vrepl-max-print-elements",
    "Vrepl-max-print-characters",
    // WarningSettings
    "W", "Werror", "Wall", "Wvalue-discard", "Wnonunit-statement", "Wenum-comment-discard",
    "Wimplausible-patterns", "WunstableInlineAccessors", "Wtostring-interpolated", "Wrecurse-with-default",
    "Wwrong-arrow", "Winfer-union", "Wunused", "Wconf", "Wshadow", "Wsafe-init",
    // OptimizerSettings
    "opt", "Yopt-specific", "opt-inline", "Yopt-inline-heuristics", "Wopt", "Yopt-log-inline", "Yopt-trace",
    // XSettings
    "X", "Xno-forwarders", "Xmax-inlines", "Xmax-inlined-trees", "Xmigration", "Xprint-types", "Xprint-diff",
    "Xprint-diff-del", "Xprint-inline", "Xprint-suspension", "Xprompt", "Xrepl-disable-display",
    "Xrepl-print-height", "Xrepl-interrupt-instrumentation", "Xverify-signatures", "Xignore-scala2-macros",
    "Ximport-suggestion-timeout", "Xsemanticdb", "Xunchecked-java-output-version", "Xcheck-macros",
    "Xmain-class", "Ximplicit-search-limit", "Xresolve-term-conflict", "Xno-generic-signatures",
    "Xdump-classes", "Xjar-compression-level", "Xkind-projector", "Xdrop-docs", "Xcook-docs", "Xread-docs",
    "Xno-enrich-error-messages", "Xdebug-macros", "Xjava-tasty", "Xearly-tasty-output",
    "Xallow-outline-from-tasty", "Xmixin-force-forwarders", "Xmacro-settings", "Xlint",
    // YSettings
    "Y", "Ycheck", "Ycheck-mods", "Ydebug", "Ydebug-trace", "Ydebug-flags", "Ydebug-missing-refs",
    "Ydebug-names", "Ydebug-pos", "Ydebug-tree-with-id", "Ydebug-type-error", "Ydebug-error",
    "Ydebug-unpickling", "Ydebug-cyclic", "Ylog", "Ylog-classpath", "YdisableFlatCpCaching", "Yreporter",
    "Yscala2-unpickler", "Yno-imports", "Yimports", "Yno-predef", "Yskip", "Ybackend-parallelism",
    "Ybackend-worker-queue", "Ystop-after", "Ystop-before", "Yshow-suppressed-errors",
    "Ylogical-package-loading", "Ydetailed-stats", "Yprint-pos", "Yprint-pos-syms", "Yno-deep-subtypes",
    "Yno-suspended-units", "Yno-patmat-opt", "Yplain-printer", "Yprint-syms", "Yprint-debug",
    "Yprint-debug-owners", "Yprint-level", "Yshow-print-errors", "Yprint-tasty", "Ytest-pickler",
    "Ytest-pickler-check", "Ycheck-reentrant", "Yforce-sbt-phases", "Ydump-sbt-inc", "Ycheck-all-patmat",
    "Ycheck-constraint-deps", "Yretain-trees", "Yshow-tree-ids", "Yfrom-tasty-ignore-list",
    "Ylegacy-lazy-vals", "Ycompile-scala2-library", "Yprofile-enabled", "Yprofile-destination",
    "Yprofile-external-tool", "Yprofile-run-gc", "Yprofile-trace", "Ybest-effort", "Ywith-best-effort-tasty",
    "Ymagic-offset-header", "Yno-kind-polymorphism", "Yexplicit-nulls", "Yno-flexible-types",
    "Yflexify-tasty", "Ysafe-init-global", "Yrequire-targetName", "Yrecheck-test", "Ycc-debug", "Ycc-new",
    "Ycc-log", "Ycc-verbose", "Ycc-print-setup", "Yexplain-lowlevel", "Yno-double-bindings",
    "Yshow-var-bounds", "Yinstrument", "Yinstrument-defs", "Yimplicit-to-given", "Yresolve-term-conflict",
    "Yno-generic-signatures", "Ydump-classes", "Yjar-compression-level", "Ykind-projector", "Ydrop-docs",
    "Ycook-docs", "Yread-docs", "Yno-decode-stacktraces", "Yno-enrich-error-messages", "Ydebug-macros",
    "Ysafe-init", "Youtput-only-tasty",
];

/// Other names dotty accepts for options of `NAMES` (`Setting.aliases`), as given.
#[rustfmt::skip]
const ALIASES: &[&str] = &[
    "--unique-id", "-noindent", "--boot-class-path", "--extension-directories", "--java-boot-class-path",
    "--java-extension-directories", "--source-path", "-cp", "--class-path", "-h", "--page-width",
    "--no-warnings", "-release", "--release", "-explaintypes", "--use-java-class-path", "-usejavacp",
    "--usejavacp", "-Xprint", "-Xshow-phases", "-Xfatal-warnings", "-Ysemanticdb", "-Xtarget", "--Xtarget",
    "-Xdrop-comments", "-Xcook-comments", "-Xpickle-java", "-Yjava-tasty", "-Ypickle-java", "-Xpickle-write",
    "-Yearly-tasty-output", "-Ypickle-write", "-Yallow-outline-from-tasty", "-stop", "-Ydrop-comments",
    "-Ycook-comments",
];

/// The prefixes of dotty's options for the JVM it runs on (`PrefixSetting`).
const PREFIXES: [&str; 2] = ["-J", "-D"];

/// Determines whether argument `arg` is an option dotty 3.9.0 does not know, which it ignores with
/// a warning (`SettingGroup.processArguments`).
pub fn is_unknown(arg: &str) -> bool {
    let name = arg.split_once(':').map_or(arg, |(name, _)| name);
    let Some(bare) = name.strip_prefix('-') else { return false };
    let bare = bare.strip_prefix('-').unwrap_or(bare);
    !NAMES.contains(&bare) && !ALIASES.contains(&name) && !PREFIXES.iter().any(|p| arg.starts_with(p))
}

#[cfg(test)]
mod tests {
    use super::is_unknown;

    #[test]
    fn knows_dottys_options() {
        for known in
            ["-Ydebug", "--Ydebug", "-Ycheck:all", "-cp", "-J-Xss8m", "-Dx=y", "-P:p:o", "-Xprint:typer"]
        {
            assert!(!is_unknown(known), "{known}");
        }
        for unknown in ["-Yfuture-lazy-vals", "-Wfoo", "--cp", "-Ydebugs", "-Xfuture:x"] {
            assert!(is_unknown(unknown), "{unknown}");
        }
        assert!(!is_unknown("Main.scala"));
    }
}
