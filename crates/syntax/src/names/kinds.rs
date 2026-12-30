// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/NameKinds.scala
//! The kinds of a unit's names: as `FreshNames` made them, simple if written in the source.

use super::{Name, Names};
use names::name_kind::NameKind;
use names::name_kinds::{
    CONTEXT_BOUND_PARAM, CONTEXT_FUNCTION_PARAM, INLINE_BINDER, LAZY_IMPLICIT, PAT_MAT_GIVEN_VAR,
    TEMP_RESULT, UNIQUE, WILDCARD_PARAM,
};

/// The separators of dotty's unique name kinds that `Names::name_kind` reads from a spelling,
/// longest first.
const SPELLED_SEPARATORS: [&str; 8] = [
    LAZY_IMPLICIT,
    CONTEXT_BOUND_PARAM,
    CONTEXT_FUNCTION_PARAM,
    INLINE_BINDER,
    PAT_MAT_GIVEN_VAR,
    TEMP_RESULT,
    WILDCARD_PARAM,
    UNIQUE,
];

/// The separators of dotty's unique name kinds whose names it makes only without a prefix:
/// `LazyImplicitName`'s `$_lazy_implicit_$1`, `ContextBoundParamName`'s `evidence$1`,
/// `TempResultName`'s `ev$1` and `WildcardParamName`'s `_$1`.
const UNPREFIXED_SEPARATORS: [&str; 4] = [LAZY_IMPLICIT, CONTEXT_BOUND_PARAM, TEMP_RESULT, WILDCARD_PARAM];

impl Names {
    /// Determines the kind of the name spelled `text`: a unique name's as `FreshNames` made it, if
    /// only so; simple if written in the source; else as its spelling suggests: a default
    /// getter's or a unique name's, `$N$` the unique name of nothing (dotty's
    /// `UniqueName.mkString`), `evidence$N`, `ev$N` and `_$N` of their kinds only without a prefix.
    pub fn name_kind(&self, text: &str) -> NameKind {
        let name = self.find(text);
        let made = name.and_then(|n| self.made.get(&n).copied().flatten());
        if let Some(kind) = made.and_then(|m| NameKind::unique(m.sep, m.num)) {
            return kind;
        }
        if self.is_written(text) {
            return NameKind::Simple;
        }
        spelled_name_kind(text)
    }

    /// Tells whether the name spelled `text`, with a `$`, is spelled so in the source and never
    /// made by `FreshNames`.
    pub fn is_written(&self, text: &str) -> bool {
        self.find(text).is_some_and(|name| self.written.contains(&name) && !self.made.contains_key(&name))
    }

    /// Notes that `name` is spelled so in the source.
    pub fn written(&mut self, name: Name) {
        if self.text(name).contains('$') {
            self.written.insert(name);
        }
    }
}

/// Guesses the kind of `name` from its spelling, as `Names::name_kind` describes.
pub fn spelled_name_kind(name: &str) -> NameKind {
    if let Some(n) = name.strip_prefix('$').and_then(|n| n.strip_suffix('$'))
        && let Ok(num) = n.parse::<u32>()
        && !n.starts_with(['0', '+'])
    {
        return NameKind::unique(UNIQUE, num).unwrap_or_default();
    }
    if let Some(getter) = NameKind::default_getter(name) {
        return getter;
    }
    let digits = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let number = &name[digits.len()..];
    let Some(num) = number.parse::<u32>().ok().filter(|_| !number.starts_with('0')) else {
        return NameKind::Simple;
    };
    let sep = SPELLED_SEPARATORS.iter().find(|&&sep| {
        digits
            .strip_suffix(sep)
            .is_some_and(|under| under.is_empty() || !UNPREFIXED_SEPARATORS.contains(&sep))
    });
    sep.and_then(|sep| NameKind::unique(sep, num)).unwrap_or_default()
}
