//! The `Type` values in scope that stand for types of level 0: parameters, implicit and given
//! members of an enclosing class, and the givens of quote pattern type variables.

use super::Healer;
use crate::defn::ref_type;
use crate::tpd::{TNodeId, Tree as T, tagged_type};
use rustc_hash::FxHashSet;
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

    /// Adds the implicit and given values `Type[T]` of class `c`, its inherited ones as seen
    /// from it unless overridden, as the evidence of their types `T`; a member of a subclass
    /// before one of its base classes (dotty's `compareOwner`).
    pub fn member_evidence(&mut self, c: SymbolId) {
        let this = ref_type(self.u, None, c);
        let this = self.u.intern_type(Type::This(this));
        let (mut seen, mut found) = (FxHashSet::default(), Vec::new());
        for base in self.u.linearization(c) {
            for d in self.u.symbol(base).decls.clone() {
                let sym = self.u.symbol(d);
                if !matches!(sym.kind, Kind::Val | Kind::Def) || !seen.insert(sym.name.clone()) {
                    continue;
                }
                if !sym.flags.has(IMPLICIT) && !sym.flags.has(GIVEN) {
                    continue;
                }
                let info = self.u.info(d);
                let info = self.u.as_seen_from(info, this, base);
                if let Some(t) = self.tagged(info) {
                    let path = ref_type(self.u, Some(this), d);
                    found.push((t, path));
                }
            }
        }
        self.evidence.extend(found.into_iter().rev());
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
