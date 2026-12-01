//! The definitions a match type's reduction reads, typed before it is reduced where they are
//! still pending.

use super::Typer;
use crate::symbols::Completion;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Completes the class members that the refinements in match type `m`, through aliases and the
    /// bounds of its scrutinee, refine, as `Protocol` of `case Key { type Protocol = t }`: reducing
    /// `m` reads them.
    pub fn complete_case_refinements(&mut self, m: TypeId) {
        let mut parts = Vec::new();
        self.u.map_type(m, &mut |_, p| {
            parts.push(p);
            None
        });
        if let Type::Match { scrutinee, .. } = *self.u.ty(m)
            && let Some(s) = self.u.sym_of(scrutinee).filter(|&s| self.u.symbol(s).kind == Kind::Type)
            && let Some(info) = self.u.known_info(s)
        {
            self.u.map_type(info, &mut |_, p| {
                parts.push(p);
                None
            });
        }

        let mut members = Vec::new();
        for p in parts {
            if let Some(s) = self.u.sym_of(p).filter(|&s| self.u.symbol(s).kind == Kind::Type) {
                self.complete_if_pending(s);
                if !matches!(self.syms.completions.get(&s), None | Some(Completion::Done)) {
                    continue;
                }
            }
            let mut t = self.u.dealias(p);
            while let Type::Refined(parent, name, _) = *self.u.ty(t) {
                let class = self.u.class_symbol(parent);
                members.extend(class.map(|c| self.u.member(c, name)).unwrap_or_default());
                t = self.u.dealias(parent);
            }
        }
        members.into_iter().for_each(|s| self.complete_if_pending(s));
    }

    fn complete_if_pending(&mut self, s: SymbolId) {
        if matches!(self.syms.completions.get(&s), Some(Completion::Pending { .. })) {
            self.complete(s);
        }
    }
}
