//! The definitions a match type's reduction reads, typed before it is reduced where they are
//! still pending.

use super::Typer;
use crate::symbols::Completion;
use tasty::{Kind, NameId, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Completes the class members that the refinements in match type or case `m`, through aliases
    /// and the bounds of its scrutinee, refine, as `Protocol` of `case Key { type Protocol = t }`:
    /// classifying and reducing `m` read them.
    pub fn complete_case_refinements(&mut self, m: TypeId) {
        let mut parts = vec![m];
        if let Type::Match { scrutinee, .. } = *self.u.ty(m)
            && let Some(s) = self.u.sym_of(scrutinee).filter(|&s| self.u.symbol(s).kind == Kind::Type)
            && let Some(info) = self.u.known_info(s)
        {
            parts.push(info);
        }

        let mut members = Vec::new();
        for (parent, name) in self.refinements(&parts) {
            let class = self.u.class_symbol(parent);
            members.extend(class.map(|c| self.u.member(c, name)).unwrap_or_default());
        }
        for s in members {
            self.complete_if_pending(s);
        }
    }

    /// Completes the members of the class of the scrutinee of the match type `pt` stands for that
    /// its cases' refinements name, as `Protocol` of `ServiceKey[T]` against
    /// `case Key { type Protocol = t }`, where pending; tells whether it completed one.
    pub fn completed_match_members(&mut self, pt: TypeId) -> bool {
        let Some(m) = self.u.underlying_match(pt) else { return false };
        let Type::Match { scrutinee, .. } = *self.u.ty(m) else { return false };
        let widened = self.u.widen(scrutinee);
        let Some(class) = self.u.class_symbol(widened) else { return false };

        let mut completed = false;
        for (_, name) in self.refinements(&[m]) {
            for s in self.u.member(class, name) {
                completed |= self.complete_if_pending(s);
            }
        }
        completed
    }

    /// Collects the refinements, parent and name, of the parts of `types` through aliases; a pending
    /// type symbol among the parts is completed first, one still being completed left out.
    fn refinements(&mut self, types: &[TypeId]) -> Vec<(TypeId, NameId)> {
        let mut parts = Vec::new();
        for &t in types {
            self.u.map_type(t, &mut |_, p| {
                parts.push(p);
                None
            });
        }

        let mut found = Vec::new();
        for p in parts {
            if let Some(s) = self.u.sym_of(p).filter(|&s| self.u.symbol(s).kind == Kind::Type) {
                self.complete_if_pending(s);
                if !matches!(self.syms.completions.get(&s), None | Some(Completion::Done)) {
                    continue;
                }
            }
            let mut t = self.u.dealias(p);
            while let Type::Refined(parent, name, _) = *self.u.ty(t) {
                found.push((parent, name));
                t = self.u.dealias(parent);
            }
        }
        found
    }

    /// Completes `s` if it is pending; tells whether it was.
    fn complete_if_pending(&mut self, s: SymbolId) -> bool {
        let pending = matches!(self.syms.completions.get(&s), Some(Completion::Pending { .. }));
        if pending {
            self.complete(s);
        }
        pending
    }
}
