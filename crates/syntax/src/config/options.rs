//! Scala compiler options read into a `Config`.

use names::nme;

use super::{Config, Features, KindProjector, SourceVersion};

/// The option that makes dotty patch the sources; two of its targets (`-new-syntax`,
/// `-old-syntax`, `-indent`, `-no-indent`) together are refused, as dotty reports them.
const REWRITE: &str = "-rewrite";

/// The `-language:` features that only silence feature warnings, or allow Scala 2 macro
/// definitions with an implementation, which the typer refuses with and without them.
const WARNING_ONLY_FEATURES: [&str; 5] =
    ["reflectiveCalls", nme::HIGHER_KINDS, "existentials", "experimental.macros", "adhocExtensions"];

/// The `-language:` features that make every top-level definition experimental, in the order
/// of `scala.language.experimental` (dotty's `experimentalAutoEnableFeatures`), as dotty's
/// `checkAndAdaptExperimentalImports` names them.
const VIRAL_FEATURES: [(Features, &str); 11] = [
    (Features::NAMED_TYPE_ARGUMENTS, "-language:experimental.experimental.namedTypeArguments"),
    (Features::GENERIC_NUMBER_LITERALS, "-language:experimental.experimental.genericNumberLiterals"),
    (Features::ERASED_DEFINITIONS, "-language:experimental.experimental.erasedDefinitions"),
    (Features::SAFER_EXCEPTIONS, "-language:experimental.experimental.saferExceptions"),
    (Features::PURE_FUNCTIONS, "-language:experimental.experimental.pureFunctions"),
    (Features::INTO, "-language:experimental.experimental.into"),
    (Features::MODULARITY, "-language:experimental.experimental.modularity"),
    (Features::PACKAGE_OBJECT_VALUES, "-language:experimental.experimental.packageObjectValues"),
    (Features::MULTI_SPREADS, "-language:experimental.experimental.multiSpreads"),
    (Features::SUB_CASES, "-language:experimental.experimental.subCases"),
    (Features::RELAXED_LAMBDA_SYNTAX, "-language:experimental.experimental.relaxedLambdaSyntax"),
];

impl Config {
    /// The settings given by scalac options such as `-source:future`, `-no-indent`,
    /// `-Xkind-projector` and `-language:experimental.erasedDefinitions`; other
    /// options are ignored.
    pub fn from_options(options: &[&str]) -> Config {
        Config::read(options, |_| {})
    }

    /// The settings given by `options`, or the first option the frontend does not implement.
    pub fn checked(options: &[&str]) -> Result<Config, String> {
        let mut unknown = None;
        let cfg = Config::read(options, |o| {
            unknown.get_or_insert_with(|| o.to_owned());
        });
        unknown.map_or(Ok(cfg), Err)
    }

    fn read(options: &[&str], mut unknown: impl FnMut(&str)) -> Config {
        let (mut cfg, mut experimental) = (Config::default(), false);
        let mut args = options.iter().copied().peekable();
        while let Some(arg) = args.next() {
            let (key, colon_value) = match arg.split_once(':') {
                Some((k, v)) => (k, Some(v)),
                None => (arg, None),
            };
            let key = key.strip_prefix('-').filter(|k| k.starts_with('-')).unwrap_or(key);
            let mut value = || colon_value.or_else(|| args.next_if(|a| !a.starts_with('-'))).unwrap_or("");
            match key {
                "-source" => {
                    let v = value();
                    match SourceVersion::parse(v) {
                        Some(sv) if sv.is_scala2() => unknown(arg),
                        Some(sv) if !sv.migrate_to_3() && v != "3.1-migration" => cfg.source_version = sv,
                        Some(sv) if v != "3.1-migration" => {
                            cfg.source_version = sv;
                            unknown(arg)
                        }
                        _ => unknown(arg),
                    }
                }
                "-no-indent" | "-noindent" => cfg.no_indent = true,
                "-old-syntax" => cfg.old_syntax = true,
                "-new-syntax" => cfg.new_syntax = true,
                "-preview" => cfg.preview = true,
                REWRITE => cfg.rewrite = true,
                "-indent" => cfg.indent = true,
                "-experimental" => experimental = true,
                "-Yexplicit-nulls" => cfg.explicit_nulls = true,
                "-language" => {
                    for name in value().split(',') {
                        match Features::named(name) {
                            Some(feature) => cfg.features.insert(feature),
                            None if WARNING_ONLY_FEATURES.contains(&name) => {}
                            None => unknown(arg),
                        }
                    }
                }
                "-Xkind-projector" | "-Ykind-projector" => match colon_value {
                    None | Some("") => cfg.kind_projector = KindProjector::Asterisks,
                    Some("underscores") => cfg.kind_projector = KindProjector::Underscores,
                    Some("disable") => cfg.kind_projector = KindProjector::Disabled,
                    Some(_) => unknown(arg),
                },
                "-Xmixin-force-forwarders" => match value() {
                    "true" => cfg.force_forwarders = true,
                    "false" => cfg.force_forwarders = false,
                    _ => unknown(arg),
                },
                "-Xcheck-macros" => cfg.check_macros = true,
                "-Xignore-scala2-macros" => cfg.ignore_scala2_macros = true,
                "-Xmax-inlines" => match value().parse() {
                    Ok(n) => cfg.max_inlines = n,
                    Err(_) => unknown(arg),
                },
                "-Ximplicit-search-limit" => match value().parse() {
                    Ok(n) => cfg.implicit_search_limit = n,
                    Err(_) => unknown(arg),
                },
                _ => {
                    if !cfg.warnings.apply(key, colon_value) {
                        unknown(arg)
                    }
                }
            }
        }
        let targets = [cfg.new_syntax, cfg.old_syntax, cfg.indent, cfg.no_indent];
        if cfg.rewrite && targets.into_iter().filter(|&t| t).count() > 1 {
            unknown(REWRITE);
        }
        let viral = VIRAL_FEATURES.iter().find(|(f, _)| cfg.features.contains(*f));
        cfg.experimental = viral.map(|&(_, why)| why).or(experimental.then_some("-experimental"));
        cfg
    }
}

#[cfg(test)]
mod tests {
    use super::Config;

    #[test]
    fn names_the_first_option_not_implemented() {
        let bad: [&[&str]; 9] = [
            &["-source"],
            &["-rewrite", "-new-syntax", "-indent"],
            &["-Xmixin-force-forwarders:junit"],
            &["-source:3.0-migration"],
            &["-source:nonsense"],
            &["-Xkind-projector:other"],
            &["-Werror"],
            &["-Wconf:any:e"],
            &["-Wunused:foo"],
        ];
        for options in bad {
            assert_eq!(Config::checked(options).err().as_deref(), Some(options[0]), "{options:?}");
        }
        let good = [
            "-nowarn",
            "-deprecation",
            "-Wunused:imports,privates",
            "-language:implicitConversions,postfixOps",
            "-language:experimental.macros",
            "-Xkind-projector:disable",
        ];
        assert!(Config::checked(&good).is_ok());
        let renamed = Config::checked(&["-Ykind-projector:underscores"]).unwrap();
        assert_eq!(renamed.kind_projector, super::KindProjector::Underscores);
        assert!(Config::checked(&["-Xignore-scala2-macros"]).unwrap().ignore_scala2_macros);
        assert!(Config::checked(&["-Yexplicit-nulls"]).unwrap().explicit_nulls);
        assert!(!Config::checked(&["-Xmixin-force-forwarders:false"]).unwrap().force_forwarders);
        assert!(Config::checked(&["-Wnonunit-statement", "-source", "3.9"]).is_ok());
        assert!(Config::checked(&["-source:3.4-migration"]).unwrap().source_version.migrating);
        assert_eq!(Config::checked(&["-Xmax-inlines", "64"]).unwrap().max_inlines, 64);
        assert_eq!(Config::checked(&["-Xmax-inlines:8"]).unwrap().max_inlines, 8);
        assert_eq!(Config::checked(&["-Ximplicit-search-limit:9"]).unwrap().implicit_search_limit, 9);
        assert_eq!(Config::checked(&["-Xmax-inlines:x"]).err().as_deref(), Some("-Xmax-inlines:x"));
    }

    #[test]
    fn rewriting_to_braces_keeps_indentation_significant() {
        let indented = |options: &[&str]| Config::checked(options).unwrap().indent_syntax();
        assert!(
            indented(&[]) && indented(&["-no-indent", "-rewrite"]) && indented(&["-new-syntax", "-rewrite"])
        );
        assert!(
            !indented(&["-no-indent"])
                && !indented(&["-old-syntax"])
                && !indented(&["-old-syntax", "-rewrite"])
        );
    }

    #[test]
    fn experimental_settings() {
        let why = |options: &[&str]| Config::checked(options).unwrap().experimental;
        assert_eq!(why(&["-experimental"]), Some("-experimental"));
        let viral = ["-language:experimental.modularity,experimental.erasedDefinitions", "-experimental"];
        assert_eq!(why(&viral), Some("-language:experimental.experimental.erasedDefinitions"));
        assert_eq!(why(&["-language:experimental.captureChecking"]), None);
    }

    #[test]
    fn a_missing_value_leaves_the_next_option() {
        assert!(Config::from_options(&["-source", "-nowarn"]).warnings.nowarn);
        assert_eq!(Config::checked(&["-source", "-nowarn"]).err().as_deref(), Some("-source"));
    }
}
