use crate::dotty_options::is_unknown;
use crate::reporting::Reporting;
use crate::wconf::WConf;
use syntax::config::Config;
use syntax::diag::{Category, Diagnostics, Level};
use syntax::source::SourceFile;

/// Dotty's error for a program with warnings under `-Werror` (`Reporter.werror`).
pub const WERROR: &str = "No warnings can be incurred under -Werror";

/// The refusal of a program with a warning a `-Wconf` rule makes an error.
pub const WCONF_ERROR: &str = "a warning is an error under -Wconf";

/// The refusal of `-java-output-version` by a backend other than the JVM's.
pub const UNSUPPORTED_JAVA_OUTPUT_VERSION: &str =
    "the typer does not support -java-output-version but on the JVM";

/// The settings that compiler options give the lowering: the frontend's, whether warnings are
/// fatal, and the macros'.
#[derive(Debug)]
pub struct Options {
    pub config: Config,
    /// `-Werror` or `-Xfatal-warnings` is given, or a `-Wconf` rule turning warnings into errors.
    pub fatal: bool,
    /// `-Werror` or `-Xfatal-warnings` is given.
    pub werror: bool,
    /// The `-Wconf` rules, none where they do not parse.
    pub wconf: WConf,
    /// The warning dotty reports at the first warning where the `-Wconf` rules do not parse.
    pub wconf_warning: Option<String>,
    pub macros: macros::Settings,
    /// The threads of `-Ybackend-parallelism N`, if given.
    pub backend_parallelism: Option<usize>,
    /// The Java release of `-java-output-version N`, if given: the class files' version and the
    /// JDK API the sources see.
    pub java_output_version: Option<u16>,
    /// The warnings dotty reports on the options given, in their order: `Option -Ykind-projector
    /// is deprecated: Use -Xkind-projector instead.`, `bad option '-Yfoo' was ignored`.
    pub option_warnings: Vec<String>,
    /// The SemanticDB files asked for, if any.
    pub semanticdb: Option<typer::semanticdb::Settings>,
}

/// Dotty's deprecated names of options the frontend reads, with the names that replace them
/// (`Deprecation.renamed`).
const RENAMED: [(&str, &str); 1] = [("-Ykind-projector", "-Xkind-projector")];

/// Dotty's options that make warnings errors.
const FATAL_WARNINGS: &[&str] = &["-Werror", "-Xfatal-warnings"];

/// Dotty's option for the number of backend threads, followed by the number or a colon and it.
const BACKEND_PARALLELISM: &[&str] = &["-Ybackend-parallelism"];

/// The largest number of threads dotty's `-Ybackend-parallelism` accepts.
const MAX_BACKEND_PARALLELISM: usize = 16;

/// Dotty's option for the Java release of the output and its aliases, followed by the release or
/// a colon and it.
const JAVA_OUTPUT_VERSION: &[&str] = &["-java-output-version", "-release", "--release"];

/// The Java releases dotty's `-java-output-version` accepts, at most the JDK's own.
const JAVA_OUTPUT_VERSIONS: std::ops::RangeInclusive<u16> = 17..=26;

/// The language features whose checks the frontend lacks: safe mode's references to definitions
/// tagged `@rejectSafe` (dotty's `SafeRefs`).
const UNCHECKED_FEATURES: [&str; 1] = ["experimental.safe"];

/// Whether option `o` enables a feature of `UNCHECKED_FEATURES`.
fn is_unchecked_feature(o: &str) -> bool {
    let Some(features) = o.strip_prefix("-language:").or_else(|| o.strip_prefix("--language:")) else {
        return false;
    };
    features.split(',').any(|f| UNCHECKED_FEATURES.contains(&f))
}

impl Options {
    /// The settings given by `options`, which ignore options without effect on the code
    /// dotty generates that the frontend does not implement, and with a warning those dotty does
    /// not know; else the first option the frontend does not implement.
    pub fn checked(options: &[&str]) -> Result<Options, String> {
        let option_warnings = option_warnings(options);
        let options: Vec<&str> = options.iter().copied().filter(|o| !is_unknown(o)).collect();
        let threads = |n: &usize| (1..=MAX_BACKEND_PARALLELISM).contains(n);
        let (backend_parallelism, options) = last_valued(&options, BACKEND_PARALLELISM, threads)?;
        let release = |n: &u16| JAVA_OUTPUT_VERSIONS.contains(n);
        let (java_output_version, options) = last_valued(&options, JAVA_OUTPUT_VERSION, release)?;
        let (semanticdb, options) = typer::semanticdb::Settings::extract(&options)?;
        let options = &options[..];
        if let Some(unchecked) = options.iter().find(|o| is_unchecked_feature(o)) {
            return Err((*unchecked).to_owned());
        }
        let (wconf, wconf_warning) = match WConf::parsed(options) {
            Ok(wconf) => (wconf, None),
            Err(warning) => (WConf::default(), Some(warning)),
        };
        let werror = options.iter().any(|o| FATAL_WARNINGS.contains(o));
        let fatal = werror || wconf.has_errors();
        let macros = macros::Settings::from_options(options);
        let rest: Vec<&str> = options
            .iter()
            .copied()
            .filter(|o| !macros::Settings::reads(o) && (!no_code_effect(o) || Config::checked(&[o]).is_ok()))
            .collect();
        let config = Config::checked(&rest)?;
        Ok(Options {
            config,
            fatal,
            werror,
            wconf,
            wconf_warning,
            macros,
            backend_parallelism,
            java_output_version,
            option_warnings,
            semanticdb,
        })
    }

    /// Reads `options` as `checked` for a driver that runs what it compiles (`scivolo`, the
    /// REPL's file mode, `scivolo-aot`); refuses `-java-output-version`, by its name.
    pub fn checked_to_run(options: &[&str]) -> Result<Options, String> {
        let checked = Options::checked(options)?;
        let release = checked.java_output_version;
        release.map_or(Ok(checked), |release| Err(format!("{} {release}", JAVA_OUTPUT_VERSION[0])))
    }

    /// Determines the threads of a run: `given` by the program's `--threads`, else
    /// `-Ybackend-parallelism`'s, else `typer::workers::DEFAULT_THREADS` (ADR 0147).
    pub fn threads(&self, given: Option<u16>) -> usize {
        given.map(usize::from).or(self.backend_parallelism).unwrap_or(typer::workers::DEFAULT_THREADS)
    }

    /// Determines the diagnostics a run shows of the warnings `diags` on the files `sources`:
    /// after `@nowarn`, `-Wconf` and the summaries of conditional warnings (`Reporting::issued`),
    /// those dotty's reporter shows (`Diagnostics::unique`), after dotty's warnings about the
    /// options; under `-nowarn` only those `-Wconf` made errors or infos.
    pub fn shown_warnings(&self, diags: Diagnostics, sources: &[SourceFile]) -> Diagnostics {
        let reporting = Reporting::new(&self.wconf, self.config.warnings, sources);
        let mut shown = Diagnostics::default();
        self.option_warnings.iter().for_each(|w| shown.warning_unpositioned(w.as_str()));
        shown.items.iter_mut().for_each(|d| d.category = Some(Category::Configuration));
        let mut shown = reporting.issued(shown);
        let issued = reporting.issued(diags);
        let issued: Vec<_> = issued.unique().into_iter().cloned().collect();
        if let Some(wconf) = self.wconf_warning.as_deref().filter(|_| !issued.is_empty()) {
            shown.warning_unpositioned(wconf);
        }
        shown.items.extend(issued);
        if self.config.warnings.nowarn {
            shown.items.retain(|d| d.level != Level::Warning);
        }
        shown
    }

    /// Determines the refusal of a program with the diagnostics `shown`: one `-Wconf` made an
    /// error, or one is a warning under `-Werror`.
    pub fn fatal_refusal(&self, shown: &Diagnostics) -> Option<&'static str> {
        let has = |level| shown.items.iter().any(|d| d.level == level);
        match has(Level::Error) {
            true => Some(WCONF_ERROR),
            false => (self.werror && has(Level::Warning)).then_some(WERROR),
        }
    }
}

/// The warnings dotty reports on the options `options`, in their order: on the deprecated ones
/// (dotty's `Setting.deprecated`) and those it does not know (`SettingGroup.processArguments`).
fn option_warnings(options: &[&str]) -> Vec<String> {
    let warning = |o: &&str| {
        if is_unknown(o) {
            return Some(format!("bad option '{o}' was ignored"));
        }
        let name = o.split_once(':').map_or(*o, |(n, _)| n);
        let &(old, new) = RENAMED.iter().find(|(old, _)| *old == name)?;
        Some(format!("Option {old} is deprecated: Use {new} instead."))
    };
    options.iter().filter_map(warning).collect()
}

/// The number of the last option among `options` named one of `names`, and the others; refuses
/// one without a number that `valid` accepts, which dotty rejects.
fn last_valued<'a, T: std::str::FromStr>(
    options: &[&'a str],
    names: &[&str],
    valid: impl Fn(&T) -> bool,
) -> Result<(Option<T>, Vec<&'a str>), String> {
    let (mut last, mut rest) = (None, Vec::new());
    let mut args = options.iter().copied();
    while let Some(arg) = args.next() {
        let (name, colon_value) = arg.split_once(':').map_or((arg, None), |(n, v)| (n, Some(v)));
        if !names.contains(&name) {
            rest.push(arg);
            continue;
        }
        let value = colon_value.or_else(|| args.next());
        let n = value.and_then(|v| v.parse::<T>().ok()).filter(&valid);
        let refused = || match colon_value {
            None => format!("{arg} {}", value.unwrap_or_default()),
            Some(_) => arg.to_owned(),
        };
        last = Some(n.ok_or_else(refused)?);
    }
    Ok((last, rest))
}

/// Whether option `o` cannot change the code of a program dotty compiles. `-Xignore-scala2-macros`
/// changes a call of a Scala 2 macro from an error to one that throws; the typer refuses the call.
fn no_code_effect(o: &str) -> bool {
    matches!(
        o,
        "-Werror"
            | "-Xfatal-warnings"
            | "-deprecation"
            | "-feature"
            | "-unchecked"
            | "-Yretain-trees"
            | "-Xcheck-macros"
            | "-explain"
            | "-Ydebug"
            | "-Xignore-scala2-macros"
    ) || ["-W", "-opt", "-Ycheck", "-J"].iter().any(|p| o.starts_with(p))
}

#[cfg(test)]
mod tests {
    use super::Options;
    use syntax::diag::{Category, Diagnostics, Nowarn};

    #[test]
    fn fatal_warnings() {
        for o in ["-Werror", "-Xfatal-warnings", "-Wconf:any:e", "-Wconf:msg=a:s,cat=deprecation:error"] {
            let options = Options::checked(&[o]).unwrap();
            assert!(options.fatal, "{o}");
        }
        for o in ["-deprecation", "-Wconf:any:silent", "-Wconf:msg=a:s,any:w"] {
            assert!(!Options::checked(&[o]).unwrap().fatal, "{o}");
        }
    }

    #[test]
    fn ignores_wconf_rules_dotty_does_not_parse() {
        let options = Options::checked(&["-Wconf:cat=deprecation:w,cat=scaladoc:ws,any:e"]).unwrap();
        assert!(!options.fatal);
        assert!(options.wconf_warning.is_some_and(|w| w.contains("unknown category: scaladoc")));
        assert!(Options::checked(&["-Werror", "-Wconf:any:x"]).unwrap().fatal);
    }

    #[test]
    fn ignores_options_without_code_effect() {
        let options = [
            "-experimental",
            "-feature",
            "-unchecked",
            "-Xcheck-macros",
            "-opt",
            "-Ycheck:all",
            "-rewrite",
            "-J-Xss8m",
            "-explain",
            "-Ydebug",
            "-Xignore-scala2-macros",
            "-language:adhocExtensions,implicitConversions",
        ];
        assert!(!Options::checked(&options).unwrap().config.check_trees);
        let lints = Options::checked(&["-Wunused:all", "-Wnonunit-statement"]).unwrap().config.warnings.lints;
        assert!(lints.contains(syntax::config::Lints::NONUNIT_STATEMENT));
    }

    #[test]
    fn refuses_safe_mode() {
        let refused = Options::checked(&["-language:experimental.captureChecking,experimental.safe"]);
        assert_eq!(
            refused.err().as_deref(),
            Some("-language:experimental.captureChecking,experimental.safe")
        );
        assert!(Options::checked(&["-language:experimental.saferExceptions"]).is_ok());
    }

    #[test]
    fn warns_on_deprecated_options_as_dotty() {
        let options = Options::checked(&["-Ykind-projector:underscores", "-Xkind-projector"]).unwrap();
        assert_eq!(
            options.option_warnings,
            ["Option -Ykind-projector is deprecated: Use -Xkind-projector instead."]
        );
    }

    #[test]
    fn warns_on_options_dotty_does_not_know() {
        let options = Options::checked(&["-Yfuture-lazy-vals", "-Ykind-projector", "-Wfoo:x"]).unwrap();
        assert_eq!(
            options.option_warnings,
            [
                "bad option '-Yfuture-lazy-vals' was ignored",
                "Option -Ykind-projector is deprecated: Use -Xkind-projector instead.",
                "bad option '-Wfoo:x' was ignored"
            ]
        );
        assert_eq!(Options::checked(&["-Yfoo", "bar"]).err().as_deref(), Some("bar"));
    }

    #[test]
    fn reads_macro_settings() {
        let o = Options::checked(&["-Xmacro-settings:a,b", "-Yretain-trees"]).unwrap();
        assert!(o.macros.retain_trees);
        assert_eq!(o.macros.macro_settings, ["a", "b"]);
    }

    #[test]
    fn reads_backend_parallelism() {
        let threads = |o: &[&str]| Options::checked(o).map(|o| o.backend_parallelism);
        assert_eq!(threads(&["-Ybackend-parallelism", "4", "-deprecation"]), Ok(Some(4)));
        assert_eq!(threads(&["-Ybackend-parallelism:16"]), Ok(Some(16)));
        assert_eq!(threads(&["-feature"]), Ok(None));
        assert_eq!(
            threads(&["-Ybackend-parallelism", "17"]).err().as_deref(),
            Some("-Ybackend-parallelism 17")
        );
        assert_eq!(threads(&["-Ybackend-parallelism:0"]).err().as_deref(), Some("-Ybackend-parallelism:0"));
    }

    #[test]
    fn reads_java_output_version() {
        let release = |o: &[&str]| Options::checked(o).map(|o| o.java_output_version);
        assert_eq!(release(&["-java-output-version", "21", "-deprecation"]), Ok(Some(21)));
        assert_eq!(release(&["-release:17"]), Ok(Some(17)));
        assert_eq!(release(&["--release", "26"]), Ok(Some(26)));
        assert_eq!(release(&["-feature"]), Ok(None));
        assert_eq!(
            release(&["-java-output-version", "16"]).err().as_deref(),
            Some("-java-output-version 16")
        );
        assert_eq!(release(&["-release:27"]).err().as_deref(), Some("-release:27"));
    }

    #[test]
    fn names_the_first_option_not_implemented() {
        assert_eq!(
            Options::checked(&["-deprecation", "-Xprint:typer", "-source:x"]).err().as_deref(),
            Some("-Xprint:typer")
        );
        assert_eq!(
            Options::checked(&["-source:3.0-migration"]).err().as_deref(),
            Some("-source:3.0-migration")
        );
    }

    #[test]
    fn running_drivers_refuse_java_output_versions() {
        assert!(Options::checked_to_run(&["-deprecation", "-feature", "-unchecked", "-Werror"]).is_ok());
        let refused = |o: &[&str]| Options::checked_to_run(o).err();
        assert_eq!(refused(&["-release", "17"]).as_deref(), Some("-java-output-version 17"));
    }

    #[test]
    fn fatal_warnings_refuse_the_warnings_shown() {
        let mut warnings = Diagnostics::default();
        warnings.warning_unpositioned("w");
        let refusal = |o: &[&str], diags: &Diagnostics| {
            let options = Options::checked(o).unwrap();
            let shown =
                options.shown_warnings(Diagnostics { items: diags.items.clone(), ..Default::default() }, &[]);
            options.fatal_refusal(&shown)
        };
        assert_eq!(refusal(&["-Werror"], &Diagnostics::default()), None);
        assert_eq!(refusal(&["-Werror", "-nowarn"], &warnings), None);
        assert_eq!(refusal(&["-Werror"], &warnings), Some(super::WERROR));
        assert_eq!(refusal(&["-Wconf:any:e"], &warnings), Some(super::WCONF_ERROR));
        assert_eq!(refusal(&["-Wconf:any:e", "-nowarn"], &warnings), Some(super::WCONF_ERROR));
        assert_eq!(refusal(&["-Werror", "-Wconf:any:s"], &warnings), None);
        assert_eq!(refusal(&["-Werror", "-Wconf:any:i"], &warnings), None);
    }

    #[test]
    fn shows_one_of_two_warnings_at_one_position() {
        let mut warnings = Diagnostics::default();
        warnings.warning_at(4, 6, 4, "The identifier `a` should not contain `$`");
        warnings.warning_at(4, 6, 4, "The identifier `a` should not contain `$`");
        warnings.warning_at(7, 8, 7, "other");
        let shown = Options::checked(&[]).unwrap().shown_warnings(warnings, &[]);
        assert_eq!(shown.items.len(), 2);
    }

    #[test]
    fn summarizes_conditional_warnings_without_their_option() {
        let mut warnings = Diagnostics::default();
        for at in [1, 5] {
            warnings.conditional_warning_at(Category::Deprecation, at, at + 1, at, "d is deprecated", None);
        }
        let shown = |o: &[&str], w: &Diagnostics| {
            let w = Diagnostics { items: w.items.clone(), ..Default::default() };
            let shown = Options::checked(o).unwrap().shown_warnings(w, &[]);
            shown.items.into_iter().map(|d| d.message).collect::<Vec<_>>()
        };
        assert_eq!(
            shown(&[], &warnings),
            ["there were 2 deprecation warnings; re-run with -deprecation for details"]
        );
        assert_eq!(shown(&["-deprecation"], &warnings), ["d is deprecated", "d is deprecated"]);
        assert_eq!(shown(&["-Wconf:cat=deprecation:w"], &warnings).len(), 2);
        assert!(shown(&["-Wconf:cat=deprecation:s"], &warnings).is_empty());
        assert!(shown(&["-Wconf:any:s"], &warnings).is_empty());
    }

    #[test]
    fn nowarn_silences_the_warnings_within_it() {
        let mut warnings = Diagnostics::default();
        warnings.warning_at(10, 12, 10, "inside");
        warnings.warning_at(30, 32, 30, "outside");
        let nowarn = |filter: &str, annotation| Nowarn {
            annotation: (annotation, annotation + 7),
            range: (annotation, 20),
            filter: Some(filter.into()),
            filter_at: annotation + 30,
        };
        warnings.nowarns = [nowarn("", 2), nowarn("msg=nothing", 3), nowarn("cat=nonsense", 4)].into();
        let options = Options::checked(&["-Wunused:nowarn"]).unwrap();
        let shown = options.shown_warnings(warnings, &[]);
        let messages: Vec<&str> = shown.items.iter().map(|d| d.message.as_str()).collect();
        assert_eq!(
            messages,
            [
                "outside",
                "Invalid message filter\nunknown category: nonsense",
                "@nowarn annotation does not suppress any warnings",
            ]
        );
        assert_eq!(shown.items[2].offset, Some(3));
    }
}
