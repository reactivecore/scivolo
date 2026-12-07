// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ExtractSemanticDB.scala
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala

use crate::semanticdb::is_global;
use names::nme;
use tasty::tags::{GIVEN, IMPLICIT, SYNTHETIC};
use tasty::{Kind, NameKind, SymbolId, Universe};

/// The name prefix of anonymous classes, functions and module values.
const ANON_PREFIX: &str = "$anon";

/// Determines whether a definition of `sym` gets no occurrence: one of a synthetic symbol but an
/// anonymous class, of the conversion of an implicit class, of a parameter of the method that
/// summons a given class instance, or one `excluded_def_or_use` excludes (dotty's `excludeDef`).
pub fn excluded_def(u: &Universe, sym: SymbolId) -> bool {
    let s = u.symbol(sym);
    s.flags.has(SYNTHETIC) && !is_anonymous_class(u, sym)
        || is_implicit_class_conversion(u, sym)
        || s.owner.is_some_and(|o| is_given_instance_summoner(u, o))
        || excluded_def_or_use(u, sym)
}

/// Determines whether `sym` occurs neither as defined nor as used: a default getter, the
/// constructor of an object or of a local class, or one `excluded_symbol` excludes (dotty's
/// `excludeDefOrUse`).
fn excluded_def_or_use(u: &Universe, sym: SymbolId) -> bool {
    let s = u.symbol(sym);
    let local_or_object = |o: SymbolId| u.is_module_class(o) || !is_global(u, sym);
    matches!(s.name_kind, NameKind::DefaultGetter(_))
        || u.is_constructor(sym) && s.owner.is_some_and(local_or_object)
        || excluded_symbol(u, sym)
}

/// Determines whether `sym` gets no name in the document: a wildcard, an anonymous function or
/// module value, or a symbol named only by a number (dotty's `excludeSymbol`, `excludeQual`).
pub fn excluded_symbol(u: &Universe, sym: SymbolId) -> bool {
    let s = u.symbol(sym);
    let wildcard = s.name == nme::WILDCARD || s.name_kind.separator() == Some(WILDCARD_PARAM_SEPARATOR);
    wildcard || s.is_term() && s.name.starts_with(ANON_PREFIX) || is_empty_numbered(u, sym)
}

/// Determines whether `sym` is synthetic but named in the source's way: not anonymous and not
/// named only by a number (dotty's `isSyntheticWithIdent`).
pub fn is_synthetic_with_ident(u: &Universe, sym: SymbolId) -> bool {
    let s = u.symbol(sym);
    s.flags.has(SYNTHETIC) && !s.name.starts_with(ANON_PREFIX) && !is_empty_numbered(u, sym)
}

/// Determines whether `sym` is an anonymous class (dotty's `isAnonymousClass`).
pub fn is_anonymous_class(u: &Universe, sym: SymbolId) -> bool {
    let s = u.symbol(sym);
    s.kind == Kind::Class && s.name.starts_with(ANON_PREFIX)
}

/// Determines whether `sym`'s name is a number of an empty name, as `$1$`, but a wildcard's, a
/// context bound's or a context function's parameter (dotty's `isEmptyNumbered`).
fn is_empty_numbered(u: &Universe, sym: SymbolId) -> bool {
    let s = u.symbol(sym);
    let kept = s.name_kind.separator().is_some_and(|sep| NAMED_PARAM_SEPARATORS.contains(&sep));
    matches!(s.name_kind, NameKind::Unique { .. }) && s.name_kind.base(&s.name) == Some("") && !kept
}

/// The separators of the unique names of wildcard, context bound and context function parameters.
const NAMED_PARAM_SEPARATORS: [&str; 3] = [WILDCARD_PARAM_SEPARATOR, "evidence$", "contextual$"];

/// The separator of the unique names of the parameters of `_ + _` (dotty's `WildcardParamName`).
const WILDCARD_PARAM_SEPARATOR: &str = "_$";

/// Determines whether `sym` is the method that converts to an implicit class of the same name
/// (dotty's `isOldStyleImplicitConversion(forImplicitClassOnly = true)`).
pub fn is_implicit_class_conversion(u: &Universe, sym: SymbolId) -> bool {
    let s = u.symbol(sym);
    let class_named = |c: &SymbolId| {
        let c = u.symbol(*c);
        c.kind == Kind::Class && c.flags.has(IMPLICIT) && c.name == s.name
    };
    s.kind == Kind::Def
        && s.flags.has(IMPLICIT)
        && s.owner.is_some_and(|o| u.symbol(o).decls.iter().any(class_named))
}

/// Determines whether `sym` is the given that summons the instance of a given class of the same
/// name (dotty's `isGivenInstanceSummoner`).
fn is_given_instance_summoner(u: &Universe, sym: SymbolId) -> bool {
    let s = u.symbol(sym);
    let class_named = |c: &SymbolId| u.symbol(*c).kind == Kind::Class && u.symbol(*c).name == s.name;
    s.kind == Kind::Def
        && s.flags.has(GIVEN)
        && s.owner.is_some_and(|o| u.symbol(o).decls.iter().any(class_named))
}
