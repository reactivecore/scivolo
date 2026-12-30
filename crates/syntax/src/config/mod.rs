// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/config/Feature.scala
//   compiler/src/dotty/tools/dotc/config/SourceVersion.scala
//   compiler/src/dotty/tools/dotc/parsing/Scanners.scala
//! What the compiler settings and language imports decide about syntax.

mod file_group;
mod migration;
mod options;
mod version;
mod warnings;

use names::nme;

pub use file_group::{FileGroup, NamesExchange};
pub use migration::{Migration, Severity};
pub use version::SourceVersion;
pub use warnings::{Lint, Lints, Warnings};

/// Language features that change scanning, parsing or typing.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Features(u32);

impl Features {
    pub const ERASED_DEFINITIONS: Features = Features(1);
    pub const MODULARITY: Features = Features(1 << 1);
    pub const POSTFIX_OPS: Features = Features(1 << 2);
    pub const CAPTURE_CHECKING: Features = Features(1 << 3);
    pub const SYMBOL_LITERALS: Features = Features(1 << 4);
    pub const RELAXED_LAMBDA_SYNTAX: Features = Features(1 << 5);
    pub const SUB_CASES: Features = Features(1 << 6);
    pub const MULTI_SPREADS: Features = Features(1 << 7);
    pub const PURE_FUNCTIONS: Features = Features(1 << 8);
    pub const INTO: Features = Features(1 << 9);
    pub const STRICT_EQUALITY: Features = Features(1 << 10);
    pub const GENERIC_NUMBER_LITERALS: Features = Features(1 << 11);
    pub const DYNAMICS: Features = Features(1 << 12);
    pub const NO_AUTO_TUPLING: Features = Features(1 << 13);
    pub const NAMED_TYPE_ARGUMENTS: Features = Features(1 << 14);
    pub const SAFER_EXCEPTIONS: Features = Features(1 << 15);
    pub const UNSAFE_NULLS: Features = Features(1 << 16);
    pub const PACKAGE_OBJECT_VALUES: Features = Features(1 << 17);
    pub const STRICT_EQUALITY_PATTERN_MATCHING: Features = Features(1 << 18);
    /// Silences the feature warnings on implicit conversions.
    pub const IMPLICIT_CONVERSIONS: Features = Features(1 << 19);
    /// Silences the feature warnings on extending a class that is not `open` in another file.
    pub const ADHOC_EXTENSIONS: Features = Features(1 << 20);

    /// The feature a `-language:` option or `import scala.language.` path names.
    pub fn named(name: &str) -> Option<Features> {
        Some(match name {
            "experimental.erasedDefinitions" => Features::ERASED_DEFINITIONS,
            "experimental.modularity" => Features::MODULARITY,
            nme::POSTFIX_OPS => Features::POSTFIX_OPS,
            "experimental.captureChecking" | "experimental.separationChecking" | "experimental.safe" => {
                Features::CAPTURE_CHECKING
            }
            "deprecated.symbolLiterals" => Features::SYMBOL_LITERALS,
            "experimental.relaxedLambdaSyntax" => Features::RELAXED_LAMBDA_SYNTAX,
            "experimental.subCases" => Features::SUB_CASES,
            "experimental.multiSpreads" => Features::MULTI_SPREADS,
            "experimental.pureFunctions" => Features::PURE_FUNCTIONS,
            "experimental.into" => Features::INTO,
            nme::STRICT_EQUALITY => Features::STRICT_EQUALITY,
            "experimental.genericNumberLiterals" => Features::GENERIC_NUMBER_LITERALS,
            nme::DYNAMICS => Features::DYNAMICS,
            nme::NO_AUTO_TUPLING => Features::NO_AUTO_TUPLING,
            "experimental.namedTypeArguments" => Features::NAMED_TYPE_ARGUMENTS,
            "experimental.saferExceptions" => Features::SAFER_EXCEPTIONS,
            nme::UNSAFE_NULLS => Features::UNSAFE_NULLS,
            "experimental.packageObjectValues" => Features::PACKAGE_OBJECT_VALUES,
            nme::STRICT_EQUALITY_PATTERN_MATCHING => Features::STRICT_EQUALITY_PATTERN_MATCHING,
            nme::IMPLICIT_CONVERSIONS => Features::IMPLICIT_CONVERSIONS,
            nme::ADHOC_EXTENSIONS => Features::ADHOC_EXTENSIONS,
            _ => return None,
        })
    }

    pub fn contains(self, f: Features) -> bool {
        self.0 & f.0 == f.0
    }

    pub fn insert(&mut self, f: Features) {
        self.0 |= f.0;
    }

    /// dotty's `ccEnabled`.
    pub fn capture_checking(self) -> bool {
        self.contains(Features::CAPTURE_CHECKING)
    }

    /// dotty's `pureFunsEnabled`: `->` is a pure function and `=>` an impure one.
    pub fn pure_functions(self) -> bool {
        self.contains(Features::PURE_FUNCTIONS) || self.capture_checking()
    }
}

/// `-Xkind-projector`: `*` (and with `underscores`, `_`) as type lambda placeholders.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum KindProjector {
    #[default]
    Disabled,
    Asterisks,
    Underscores,
}

/// The settings of one compilation unit that the scanner reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Config {
    pub source_version: SourceVersion,
    /// `-no-indent`.
    pub no_indent: bool,
    /// `-indent`.
    pub indent: bool,
    /// `-old-syntax`.
    pub old_syntax: bool,
    /// `-new-syntax`.
    pub new_syntax: bool,
    /// `-preview`.
    pub preview: bool,
    pub features: Features,
    /// The setting that makes every top-level definition experimental, as dotty names it:
    /// `-language:experimental.f` for a feature `f` that does that, else `-experimental`.
    pub experimental: Option<&'static str>,
    pub kind_projector: KindProjector,
    pub warnings: Warnings,
    /// `-Yexplicit-nulls`.
    pub explicit_nulls: bool,
    /// The REPL compiles the unit (dotty's `Mode.Interactive`).
    pub interactive: bool,
    /// Not `-Xmixin-force-forwarders:false`: a class gets a forwarder to each concrete trait
    /// method it inherits, not only where dotty's `needsMixinForwarder` requires one.
    pub force_forwarders: bool,
    /// `-rewrite`.
    pub rewrite: bool,
    /// The dependencies sbt's Zinc reads are extracted (dotty's `runZincPhases`).
    pub zinc: bool,
    /// The SemanticDB occurrences are extracted (dotty's `-Xsemanticdb`).
    pub semanticdb: bool,
    /// The group of the unit's files this process compiles; the bodies of the other files'
    /// members are left out where they cannot change this group's output (ADR 0158).
    pub file_group: Option<FileGroup>,
    /// How the processes of a run agree on the numbers of `$N$` names.
    pub names_exchange: Option<NamesExchange>,
    /// A refused file refuses the whole unit at once, unless a file waits for a macro of the run:
    /// the output is an executable, which needs every file.
    pub needs_every_file: bool,
    /// How many inline calls may expand one inside another (`-Xmax-inlines`).
    pub max_inlines: u32,
    /// How many candidates the implicit searches nested in one candidate may try
    /// (`-Ximplicit-search-limit`).
    pub implicit_search_limit: u32,
    /// `-Xcheck-macros`: the trees macros build are checked as dotty's `QuotesImpl` checks them.
    pub check_macros: bool,
    /// `-Xignore-scala2-macros`: a call of a Scala 2 macro warns and throws when run.
    pub ignore_scala2_macros: bool,
    /// The lowered trees are checked once, after the last phase, and a finding refuses the unit;
    /// no option sets it (`-Ycheck` is ignored).
    pub check_trees: bool,
}

/// The default of `-Xmax-inlines`.
pub const MAX_INLINES: u32 = 32;
/// The default of `-Ximplicit-search-limit`.
pub const IMPLICIT_SEARCH_LIMIT: u32 = 50_000;

impl Default for Config {
    fn default() -> Self {
        Config {
            source_version: SourceVersion::V3_9,
            no_indent: false,
            indent: false,
            old_syntax: false,
            new_syntax: false,
            preview: false,
            features: Features::default(),
            experimental: None,
            kind_projector: KindProjector::Disabled,
            warnings: Warnings::default(),
            explicit_nulls: false,
            interactive: false,
            force_forwarders: true,
            rewrite: false,
            zinc: false,
            semanticdb: false,
            file_group: None,
            names_exchange: None,
            needs_every_file: false,
            max_inlines: MAX_INLINES,
            implicit_search_limit: IMPLICIT_SEARCH_LIMIT,
            check_macros: false,
            ignore_scala2_macros: false,
            check_trees: false,
        }
    }
}

impl Config {
    /// Whether `for` comprehensions follow the rules of 3.8 (dotty's `enablesBetterFors`).
    pub fn enables_better_fors(&self) -> bool {
        let v = self.source_version;
        v.is_at_least(SourceVersion::V3_8) || v.is_at_least(SourceVersion::V3_7) && self.preview
    }

    /// Whether indentation is significant, as dotty's `indentSyntax` with `allowIndent`: also
    /// under `-no-indent -rewrite`, which rewrites indentation to braces.
    pub fn indent_syntax(&self) -> bool {
        let no_indent =
            self.no_indent || self.old_syntax || self.source_version.migrate_to_3() && !self.indent;
        !no_indent || self.no_indent && self.rewrite
    }
}
