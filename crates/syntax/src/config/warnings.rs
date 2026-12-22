// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/config/ScalaSettings.scala
//! The warning settings: `-nowarn`, the categories of conditional warnings and the `-W` lints.

use crate::diag::Category;

/// The warning settings of a run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Warnings {
    /// `-nowarn`.
    pub nowarn: bool,
    /// `-deprecation`: deprecation warnings are shown, not only counted in a summary.
    pub deprecation: bool,
    /// `-feature`: feature warnings are shown, not only counted in a summary.
    pub feature: bool,
    /// `-unchecked`, on by default: unchecked warnings are shown.
    pub unchecked: bool,
    pub lints: Lints,
}

impl Default for Warnings {
    fn default() -> Self {
        Warnings {
            nowarn: false,
            deprecation: false,
            feature: false,
            unchecked: true,
            lints: Lints::default(),
        }
    }
}

impl Warnings {
    /// Determines whether the warnings of `category` are shown, not only counted in a summary.
    pub fn shows(&self, category: Category) -> bool {
        match category {
            Category::Configuration => true,
            Category::Deprecation => self.deprecation,
            Category::Feature => self.feature,
            Category::Unchecked => self.unchecked,
        }
    }
}

/// A lint of dotty's `-W` options, as dotty's `Whas`, `WunusedHas` and `WshadowHas` ask for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lint {
    ValueDiscard,
    NonunitStatement,
    EnumCommentDiscard,
    ImplausiblePatterns,
    UnstableInlineAccessors,
    TostringInterpolated,
    RecurseWithDefault,
    WrongArrow,
    InferUnion,
    SafeInit,
    /// `-Wunused:imports`, also by `linted`.
    UnusedImports,
    /// `-Wunused:privates`, also by `linted`.
    UnusedPrivates,
    /// `-Wunused:locals`, also by `linted`.
    UnusedLocals,
    /// `-Wunused:explicits`, also by `params`.
    UnusedExplicits,
    /// `-Wunused:implicits`, also by `params` and `linted`.
    UnusedImplicits,
    /// `-Wunused:params` itself.
    UnusedParams,
    UnusedPatvars,
    /// `-Wunused:linted` itself.
    UnusedLinted,
    /// `-Wunused:nowarn`: `@nowarn` annotations that suppress no warning.
    UnusedNowarn,
    ShadowPrivate,
    ShadowTypeParameter,
}

/// The `-W` options given: `-Wall`, the boolean lints and the choices of `-Wunused` and
/// `-Wshadow`, before `-Wall` and the groups of choices imply others.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Lints(u32);

/// The boolean `-W` options, without `-W`, and their lints.
const BOOLEAN_LINTS: [(&str, Lints); 11] = [
    ("all", Lints::ALL),
    ("value-discard", Lints::VALUE_DISCARD),
    ("nonunit-statement", Lints::NONUNIT_STATEMENT),
    ("enum-comment-discard", Lints::ENUM_COMMENT_DISCARD),
    ("implausible-patterns", Lints::IMPLAUSIBLE_PATTERNS),
    ("unstableInlineAccessors", Lints::UNSTABLE_INLINE_ACCESSORS),
    ("tostring-interpolated", Lints::TOSTRING_INTERPOLATED),
    ("recurse-with-default", Lints::RECURSE_WITH_DEFAULT),
    ("wrong-arrow", Lints::WRONG_ARROW),
    ("infer-union", Lints::INFER_UNION),
    ("safe-init", Lints::SAFE_INIT),
];

/// The choices of `-Wunused:`.
const UNUSED_CHOICES: [(&str, Lints); 10] = [
    ("nowarn", Lints::UNUSED_NOWARN),
    ("all", Lints::UNUSED_ALL),
    ("imports", Lints::UNUSED_IMPORTS),
    ("privates", Lints::UNUSED_PRIVATES),
    ("locals", Lints::UNUSED_LOCALS),
    ("explicits", Lints::UNUSED_EXPLICITS),
    ("implicits", Lints::UNUSED_IMPLICITS),
    ("params", Lints::UNUSED_PARAMS),
    ("patvars", Lints::UNUSED_PATVARS),
    ("linted", Lints::UNUSED_LINTED),
];

/// The choices of `-Wshadow:`.
const SHADOW_CHOICES: [(&str, Lints); 3] = [
    ("all", Lints::SHADOW_ALL),
    ("private-shadow", Lints::SHADOW_PRIVATE),
    ("type-parameter-shadow", Lints::SHADOW_TYPE_PARAMETER),
];

/// The options with choices, without `-W`, and their choices.
const CHOICE_LINTS: [(&str, &[(&str, Lints)]); 2] =
    [("unused", &UNUSED_CHOICES), ("shadow", &SHADOW_CHOICES)];

impl Lints {
    pub const ALL: Lints = Lints(1);
    pub const VALUE_DISCARD: Lints = Lints(1 << 1);
    pub const NONUNIT_STATEMENT: Lints = Lints(1 << 2);
    pub const ENUM_COMMENT_DISCARD: Lints = Lints(1 << 3);
    pub const IMPLAUSIBLE_PATTERNS: Lints = Lints(1 << 4);
    pub const UNSTABLE_INLINE_ACCESSORS: Lints = Lints(1 << 5);
    pub const TOSTRING_INTERPOLATED: Lints = Lints(1 << 6);
    pub const RECURSE_WITH_DEFAULT: Lints = Lints(1 << 7);
    pub const WRONG_ARROW: Lints = Lints(1 << 8);
    pub const INFER_UNION: Lints = Lints(1 << 9);
    pub const SAFE_INIT: Lints = Lints(1 << 10);
    pub const UNUSED_NOWARN: Lints = Lints(1 << 11);
    pub const UNUSED_ALL: Lints = Lints(1 << 12);
    pub const UNUSED_IMPORTS: Lints = Lints(1 << 13);
    pub const UNUSED_PRIVATES: Lints = Lints(1 << 14);
    pub const UNUSED_LOCALS: Lints = Lints(1 << 15);
    pub const UNUSED_EXPLICITS: Lints = Lints(1 << 16);
    pub const UNUSED_IMPLICITS: Lints = Lints(1 << 17);
    pub const UNUSED_PARAMS: Lints = Lints(1 << 18);
    pub const UNUSED_PATVARS: Lints = Lints(1 << 19);
    pub const UNUSED_LINTED: Lints = Lints(1 << 20);
    pub const SHADOW_ALL: Lints = Lints(1 << 21);
    pub const SHADOW_PRIVATE: Lints = Lints(1 << 22);
    pub const SHADOW_TYPE_PARAMETER: Lints = Lints(1 << 23);

    /// Reads the option `-W<name>` or `-W<name>:<choices>`; `None` if it is no lint option or
    /// names a choice dotty does not have.
    pub fn named(name: &str, choices: Option<&str>) -> Option<Lints> {
        let Some(choices) = choices else {
            return BOOLEAN_LINTS.iter().find(|(n, _)| *n == name).map(|&(_, l)| l);
        };
        let (_, known) = CHOICE_LINTS.iter().find(|(n, _)| *n == name)?;
        let mut lints = Lints::default();
        for choice in choices.split(',') {
            lints.insert(known.iter().find(|(n, _)| *n == choice)?.1);
        }
        Some(lints)
    }

    pub fn contains(self, l: Lints) -> bool {
        self.0 & l.0 == l.0
    }

    pub fn insert(&mut self, l: Lints) {
        self.0 |= l.0;
    }

    /// Determines whether `lint` is enabled, by its own option, a group of choices or `-Wall`
    /// (dotty's `Whas`, `WunusedHas`, `WshadowHas`).
    pub fn has(self, lint: Lint) -> bool {
        let given = |l: Lints| self.contains(Lints::ALL) || self.contains(l);
        let unused = |l: Lints| given(Lints::UNUSED_ALL) || given(l);
        let shadow = |l: Lints| given(Lints::SHADOW_ALL) || given(l);
        match lint {
            Lint::ValueDiscard => given(Lints::VALUE_DISCARD),
            Lint::NonunitStatement => given(Lints::NONUNIT_STATEMENT),
            Lint::EnumCommentDiscard => given(Lints::ENUM_COMMENT_DISCARD),
            Lint::ImplausiblePatterns => given(Lints::IMPLAUSIBLE_PATTERNS),
            Lint::UnstableInlineAccessors => given(Lints::UNSTABLE_INLINE_ACCESSORS),
            Lint::TostringInterpolated => given(Lints::TOSTRING_INTERPOLATED),
            Lint::RecurseWithDefault => given(Lints::RECURSE_WITH_DEFAULT),
            Lint::WrongArrow => given(Lints::WRONG_ARROW),
            Lint::InferUnion => given(Lints::INFER_UNION),
            Lint::SafeInit => given(Lints::SAFE_INIT),
            Lint::UnusedImports => unused(Lints::UNUSED_IMPORTS) || unused(Lints::UNUSED_LINTED),
            Lint::UnusedPrivates => unused(Lints::UNUSED_PRIVATES) || unused(Lints::UNUSED_LINTED),
            Lint::UnusedLocals => unused(Lints::UNUSED_LOCALS) || unused(Lints::UNUSED_LINTED),
            Lint::UnusedExplicits => unused(Lints::UNUSED_EXPLICITS) || unused(Lints::UNUSED_PARAMS),
            Lint::UnusedImplicits => {
                unused(Lints::UNUSED_IMPLICITS)
                    || unused(Lints::UNUSED_PARAMS)
                    || unused(Lints::UNUSED_LINTED)
            }
            Lint::UnusedParams => unused(Lints::UNUSED_PARAMS),
            Lint::UnusedPatvars => unused(Lints::UNUSED_PATVARS),
            Lint::UnusedLinted => unused(Lints::UNUSED_LINTED),
            Lint::UnusedNowarn => unused(Lints::UNUSED_NOWARN),
            Lint::ShadowPrivate => shadow(Lints::SHADOW_PRIVATE),
            Lint::ShadowTypeParameter => shadow(Lints::SHADOW_TYPE_PARAMETER),
        }
    }

    /// Whether any `-Wunused` choice or `-Wall` is given (dotty's `WunusedHas.any`).
    pub fn any_unused(self) -> bool {
        self.contains(Lints::ALL) || UNUSED_CHOICES.iter().any(|&(_, l)| self.contains(l))
    }

    /// Whether any `-Wshadow` choice or `-Wall` is given (dotty's `WshadowHas.any`).
    pub fn any_shadow(self) -> bool {
        self.contains(Lints::ALL) || SHADOW_CHOICES.iter().any(|&(_, l)| self.contains(l))
    }
}

impl Warnings {
    /// Applies option `key` (with its value after `:`, if any); `false` if it is no warning
    /// option this type knows.
    pub fn apply(&mut self, key: &str, colon_value: Option<&str>) -> bool {
        match (key, colon_value) {
            ("-nowarn" | "-no-warnings", None) => self.nowarn = true,
            ("-deprecation", None) => self.deprecation = true,
            ("-feature", None) => self.feature = true,
            ("-unchecked", None) => self.unchecked = true,
            _ => match key.strip_prefix("-W").and_then(|name| Lints::named(name, colon_value)) {
                Some(lints) => self.lints.insert(lints),
                None => return false,
            },
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{Lint, Warnings};

    fn given(options: &[(&str, Option<&str>)]) -> Warnings {
        let mut w = Warnings::default();
        options.iter().for_each(|&(k, v)| assert!(w.apply(k, v), "{k}"));
        w
    }

    #[test]
    fn implies_lints_as_dotty() {
        let w = given(&[("-Wunused", Some("linted"))]);
        let has = |l| w.lints.has(l);
        assert!(has(Lint::UnusedImports) && has(Lint::UnusedImplicits) && !has(Lint::UnusedExplicits));
        let all = given(&[("-Wall", None)]).lints;
        assert!(all.has(Lint::UnusedPatvars) && all.has(Lint::ValueDiscard) && all.has(Lint::ShadowPrivate));
        assert!(all.any_unused() && !Warnings::default().lints.any_unused());
        let params = given(&[("-Wunused", Some("params")), ("-Wshadow", Some("all"))]).lints;
        assert!(params.has(Lint::UnusedExplicits) && params.has(Lint::ShadowTypeParameter));
    }

    #[test]
    fn refuses_unknown_choices() {
        let mut w = Warnings::default();
        assert!(!w.apply("-Wunused", Some("imports,foo")));
        assert!(!w.apply("-Wunused", None));
        assert!(!w.apply("-Wfoo", None));
        assert!(w.apply("-deprecation", None) && w.deprecation && w.unchecked);
    }
}
