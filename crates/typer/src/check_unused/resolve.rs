// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//! Which definition or import a reference resolves to, by the precedence of the scopes around it
//! (dotty's `CheckUnused.resolveUsage`, `matchingSelector`, `PrecedenceLevels`).

use super::imports::{Import, SelectorKind};
use super::members::{same_site, user_symbol};
use super::{CheckUnused, Scope};
use crate::Typer;
use syntax::ast::Span;
use tasty::tags::{GIVEN, IMPLICIT};
use tasty::{SymbolId, TypeId};

/// How a name is bound, the strongest first (dotty's `PrecedenceLevels`); a definition of the
/// source file, the strongest, ends the search.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Precedence {
    NamedImport,
    Wildcard,
    /// A root import or a definition of another source file in an enclosing package.
    OtherUnit,
    None,
}

/// A reference to resolve: its symbol, the name written if it differs, and the prefix it is
/// selected from, if any.
#[derive(Clone, Copy)]
pub struct Reference<'n> {
    pub sym: SymbolId,
    pub name: Option<&'n str>,
    pub prefix: Option<TypeId>,
}

impl CheckUnused {
    /// Records a reference to `sym`, written `name` if given and selected from `prefix`, as a use of
    /// `sym` unless a definition around it is `sym`, and as a use of the import selector the scopes
    /// around it bind it by, the innermost of the highest precedence, if `imports`: none for code
    /// of an inline expansion (dotty's `resolveUsage`).
    pub fn resolve_usage(
        &mut self,
        typer: &mut Typer,
        sym: SymbolId,
        name: Option<&str>,
        prefix: Option<TypeId>,
        imports: bool,
    ) {
        let user = user_symbol(typer, sym);
        if !is_unresolved(typer, user) && !self.is_enclosing(typer, user) {
            self.ref_usage(typer, user);
        }
        self.resolve_import(typer, sym, name, prefix, imports);
    }

    /// Records a reference to `sym` as `resolve_usage` does, but only as a use of an import
    /// selector. Not resolved: constructors, the root packages and the members of `Any`, `AnyRef`,
    /// `Matchable`, `AnyVal`.
    pub fn resolve_import(
        &mut self,
        typer: &mut Typer,
        sym: SymbolId,
        name: Option<&str>,
        prefix: Option<TypeId>,
        imports: bool,
    ) {
        let sym = user_symbol(typer, sym);
        if !imports || is_unresolved(typer, sym) {
            return;
        }
        let r = Reference { sym, name, prefix };
        let local = typer.u.symbol(sym).owner.is_some_and(|o| typer.u.symbol(o).is_term());
        let (mut precedence, mut importer) = (Precedence::None, None);
        for i in (0..self.scopes.len()).rev() {
            match self.scopes[i] {
                Scope::Import(k) => {
                    let Some((sel, wildcard)) = self.matching_selector(typer, k, r) else { continue };
                    let level = if wildcard { Precedence::Wildcard } else { Precedence::NamedImport };
                    if level < precedence {
                        (precedence, importer) = (level, Some(sel));
                    }
                }
                Scope::Owner(o) if local => {
                    if typer.u.symbol(sym).owner == Some(o) {
                        break;
                    }
                }
                Scope::Owner(o) => {
                    if !self.is_member_of(typer, o, r) {
                        continue;
                    }
                    if typer.u.symbol(sym).is_package() || self.defined.contains(&sym) {
                        importer = None;
                        break;
                    }
                    if Precedence::OtherUnit < precedence {
                        precedence = Precedence::OtherUnit;
                    }
                }
            }
        }
        if let Some(sel) = importer {
            self.use_selector(sel);
        }
    }

    /// The selector of import `k` that binds reference `r`, and whether it is a wildcard; an
    /// unimport of `r`'s name that a wildcard follows counts as used (dotty's `matchingSelector`).
    fn matching_selector(&mut self, typer: &mut Typer, k: usize, r: Reference) -> Option<(Span, bool)> {
        let Import { qual, ref selectors, .. } = self.imports[k];
        let selectors = selectors.clone();
        let sym_name = typer.u.symbol(r.sym).name.clone();
        for (i, sel) in selectors.iter().enumerate() {
            let matches = match sel.kind {
                SelectorKind::Wildcard { given } => {
                    r.name.is_none_or(|n| n == sym_name)
                        && self.has_member(typer, qual, &sym_name, r.sym)
                        && match given {
                            true => self.is_given_of(typer, r, qual, sel.bound),
                            false => !typer.u.symbol(r.sym).flags.has(GIVEN),
                        }
                }
                SelectorKind::Unimport => {
                    let wildcard_follows = selectors[i + 1..]
                        .iter()
                        .any(|s| matches!(s.kind, SelectorKind::Wildcard { given: false }));
                    if r.name.is_some_and(|n| n == sel.name)
                        && wildcard_follows
                        && self.has_member_named(typer, qual, &sel.name)
                    {
                        self.use_selector(sel.span);
                    }
                    false
                }
                SelectorKind::Named => {
                    r.name.is_none_or(|n| n == sel.rename)
                        && r.prefix.is_none_or(|p| same_site(typer, qual, p))
                        && self.has_member(typer, qual, &sel.name, r.sym)
                }
            };
            if matches {
                let wildcard = matches!(sel.kind, SelectorKind::Wildcard { .. });
                return Some((sel.span, wildcard));
            }
        }
        None
    }

    /// Whether reference `r` is to a given or implicit of `qual` whose type conforms to `bound`, a
    /// `given T` selector's.
    fn is_given_of(&self, typer: &mut Typer, r: Reference, qual: TypeId, bound: Option<TypeId>) -> bool {
        let flags = typer.u.symbol(r.sym).flags;
        if !flags.has(GIVEN) && !flags.has(IMPLICIT) {
            return false;
        }
        let conforms = bound.is_none_or(|b| {
            let info = typer.u.info(r.sym);
            let result = typer.final_result(info);
            typer.u.is_subtype(result, b)
        });
        conforms && r.prefix.is_none_or(|p| same_site(typer, qual, p))
    }

    /// Whether reference `r` is to a member of class or package `owner`, the innermost definition
    /// of a scope (dotty's `checkMember`).
    fn is_member_of(&mut self, typer: &mut Typer, owner: SymbolId, r: Reference) -> bool {
        let Some(sym_owner) = typer.u.symbol(r.sym).owner else { return false };
        let sym_name = typer.u.symbol(r.sym).name.clone();
        if r.name.is_some_and(|n| n != sym_name) {
            return false;
        }
        if typer.u.symbol(owner).is_package() {
            return sym_owner == owner;
        }
        if !typer.u.is_class(owner) || !typer.u.is_class(sym_owner) {
            return false;
        }
        let this = typer.u.this_type(owner);
        typer.u.base_classes(this).contains(&sym_owner)
            && typer.type_members(this, &sym_name).contains(&r.sym)
    }
}

/// Whether a reference to `s` is not resolved: a constructor, a root package or a member of a top
/// class.
fn is_unresolved(typer: &Typer, s: SymbolId) -> bool {
    typer.u.is_constructor(s) || is_root(typer, s) || is_top_member(typer, s)
}

/// Whether `s` is the root or the empty package.
fn is_root(typer: &Typer, s: SymbolId) -> bool {
    s == typer.u.root()
        || typer.u.symbol(s).is_package() && typer.u.symbol(s).name == names::nme::EMPTY_PACKAGE
}

/// Whether `s` is a member of `Any`, `AnyRef`, `Matchable` or `AnyVal` (dotty's `topClasses`).
fn is_top_member(typer: &Typer, s: SymbolId) -> bool {
    let defn = typer.u.defn();
    let top = [Some(defn.any), Some(defn.matchable), Some(defn.object), defn.any_val];
    top.contains(&typer.u.symbol(s).owner)
}
