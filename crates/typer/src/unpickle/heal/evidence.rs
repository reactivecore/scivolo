//! The `Type` values in scope that stand for types of level 0: parameters, implicit and given
//! members of an enclosing class or an import, and the givens of quote pattern type variables.

use super::Healer;
use crate::defn::ref_type;
use crate::inlining::import_selectors;
use crate::tpd::{TNodeId, Tpd, Tree as T, tagged_type};
use names::nme;
use rustc_hash::FxHashSet;
use syntax::names::Names;
use tasty::tags::{GIVEN, IMPLICIT};
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

impl Healer<'_> {
    /// Adds parameter `p`, if it is a `Type[T]` of a type `T` of level 0, as the evidence of `T`.
    pub fn parameter_evidence(&mut self, p: TNodeId) {
        let (T::ValDef { .. }, Some(s)) = (self.tpd.tree(p), self.tpd.sym(p)) else { return };
        let info = self.u.info(s);
        if let Some(t) = self.tagged(info) {
            let path = ref_type(self.u, None, s);
            self.evidence.push((t, path));
        }
    }

    /// Adds block statement `stat`, if it is an implicit or given value `Type[T]` of a type `T` of
    /// level 0, as the evidence of `T` in the statements after it.
    pub fn local_evidence(&mut self, stat: TNodeId) {
        let (T::ValDef { .. }, Some(s)) = (self.tpd.tree(stat), self.tpd.sym(stat)) else { return };
        if !self.u.symbol(s).flags.has(IMPLICIT) && !self.u.symbol(s).flags.has(GIVEN) {
            return;
        }
        self.parameter_evidence(stat);
    }

    /// Adds the evidence statement `stat` imports, if it is an import (`import_evidence`).
    pub fn imported_evidence(&mut self, stat: TNodeId) {
        let found = import_evidence(self.u, self.tpd, self.names, self.quotes.type_class, stat);
        self.evidence.extend(found);
    }

    /// Adds the evidence of class `c` (`class_evidence`).
    pub fn member_evidence(&mut self, c: SymbolId) {
        let found = class_evidence(self.u, self.quotes.type_class, c);
        self.evidence.extend(found);
    }

    fn tagged(&mut self, info: TypeId) -> Option<TypeId> {
        evidence_type(self.u, self.quotes.type_class, info)
    }

    /// Adds the givens of the type variables of the quote patterns in `pat` as their evidence.
    pub fn pattern_evidence(&mut self, pat: TNodeId) {
        let mut todo = vec![pat];
        while let Some(t) = todo.pop() {
            if let T::QuotePattern { bindings, .. } = *self.tpd.tree(t) {
                for b in self.tpd.items(bindings).to_vec() {
                    let Some(v) = self.tpd.sym(b) else { continue };
                    if let Some(given) = self.tpd.pattern_given(v) {
                        let path = self.u.intern_type(Type::Sym(None, given));
                        let tpe = self.u.intern_type(Type::Sym(None, v));
                        self.evidence.push((tpe, path));
                    }
                }
            }
            todo.extend(self.tpd.children(t));
        }
    }
}

/// Lists the implicit and given values `Type[T]` (`type_class`) of class `c`, its inherited ones
/// as seen from it unless overridden, as (`TaggedType::tpe` of `T`, path from `c.this`), innermost
/// last: a member of a subclass after one of its base classes (dotty's `compareOwner`).
pub fn class_evidence(u: &mut Universe, type_class: SymbolId, c: SymbolId) -> Vec<(TypeId, TypeId)> {
    let this = ref_type(u, None, c);
    let this = u.intern_type(Type::This(this));
    members_evidence(u, type_class, (this, c))
}

/// Lists the implicit and given values `Type[T]` (`type_class`) that import statement `imp` brings
/// into scope, as `class_evidence` lists those of a class, with their paths from the imported one:
/// those it names, also renamed, and for a wildcard the implicit ones, for a `given` selector the
/// given ones too, for `given T` those of type `T`, other than those it renames or hides (dotty's
/// `ImportInfo.importedImplicits`). None for another statement or a path of no class type.
pub fn import_evidence(
    u: &mut Universe,
    tpd: &Tpd,
    names: &Names,
    type_class: SymbolId,
    imp: TNodeId,
) -> Vec<(TypeId, TypeId)> {
    let T::Import { expr, selectors, export: false } = *tpd.tree(imp) else { return Vec::new() };
    let Some(path) = tpd.get(expr).tpe else { return Vec::new() };
    let widened = u.widen(path);
    let Some(class) = u.class_symbol(widened) else { return Vec::new() };
    let selectors = import_selectors(tpd, names, selectors);
    let wildcard = selectors.iter().any(|(imported, ..)| imported == nme::WILDCARD);
    let bounds: Vec<Option<TypeId>> = (selectors.iter())
        .filter(|(imported, ..)| imported.is_empty())
        .map(|&(.., bound)| bound.map(|b| tpd.tpe(b)))
        .collect();

    let mut found = members_evidence(u, type_class, (path, class));
    found.retain(|&(_, tag)| {
        let Some(member) = u.sym_of(tag) else { return false };
        match selectors.iter().find(|(imported, ..)| *imported == u.symbol(member).name) {
            Some((_, renamed, _)) => renamed != nme::WILDCARD,
            None if bounds.is_empty() => wildcard && u.symbol(member).flags.has(IMPLICIT),
            None => {
                let info = u.member_info(path, member);
                bounds.iter().any(|bound| bound.is_none_or(|b| u.is_subtype(info, b)))
            }
        }
    });
    found
}

/// Lists the evidence `class_evidence` lists of the members of `prefix`, of class `c`, their paths
/// from `prefix`, with the fields of its parameters, as `t` of `class C[T](using val t: Type[T])`.
fn members_evidence(
    u: &mut Universe,
    type_class: SymbolId,
    (prefix, c): (TypeId, SymbolId),
) -> Vec<(TypeId, TypeId)> {
    let (mut seen, mut found) = (FxHashSet::default(), Vec::new());
    for base in u.linearization(c) {
        for d in u.symbol(base).decls.clone() {
            let sym = u.symbol(d);
            let member = sym.is_term_member() || sym.kind == Kind::Param && !sym.is_private();
            if !member || !seen.insert(sym.name.clone()) {
                continue;
            }
            if !sym.flags.has(IMPLICIT) && !sym.flags.has(GIVEN) {
                continue;
            }
            let info = u.info(d);
            let info = u.as_seen_from(info, prefix, base);
            if let Some(t) = evidence_type(u, type_class, info) {
                let path = ref_type(u, Some(prefix), d);
                found.push((t, path));
            }
        }
    }
    found.reverse();
    found
}

/// Finds the type of level 0 `info` is the `Type` of (`type_class`), if it is one, dealiased, as
/// `TaggedType::tpe`.
pub fn evidence_type(u: &mut Universe, type_class: SymbolId, info: TypeId) -> Option<TypeId> {
    let Type::Applied(tycon, args) = *u.ty(info) else { return None };
    if u.class_symbol(tycon) != Some(type_class) {
        return None;
    }
    let &arg = u.types_of(args).first()?;
    let arg = u.dealias(arg);
    tagged_type(u, arg).map(|t| t.tpe)
}
