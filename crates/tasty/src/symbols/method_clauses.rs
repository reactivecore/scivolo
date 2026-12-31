//! The parameter clauses and result of method types.

use super::{Kind, SymbolId, Universe};
use crate::types::{Binder, NameId, Type, TypeId};

/// The binder and parameters of each value parameter clause of a method type.
pub type Clauses = Vec<(Binder, Vec<(NameId, TypeId)>)>;

impl Universe {
    /// The binder and parameters of each value parameter clause of method type `t`.
    pub fn method_clauses(&self, mut t: TypeId) -> Clauses {
        let mut out = Vec::new();
        while let Type::Poly { result, .. } | Type::Method { result, .. } = *self.ty(t) {
            if let Type::Method { binder, params, .. } = *self.ty(t) {
                out.push((binder, self.params_of(params).to_vec()));
            }
            t = result;
        }
        out
    }

    /// The result type of method type `t` after all its clauses.
    pub fn result_type(&self, mut t: TypeId) -> TypeId {
        while let Type::Poly { result, .. } | Type::Method { result, .. } = *self.ty(t) {
            t = result;
        }
        t
    }

    /// The binder of each type-parameter clause of method type `t` and its number of parameters.
    pub fn poly_binders(&self, mut t: TypeId) -> Vec<(Binder, usize)> {
        let mut out = Vec::new();
        while let Type::Poly { result, .. } | Type::Method { result, .. } = *self.ty(t) {
            if let Type::Poly { binder, params, .. } = *self.ty(t) {
                out.push((binder, self.params_of(params).len()));
            }
            t = result;
        }
        out
    }

    /// The type of member `m` of `prefix`, its references to its own type parameters made references
    /// to the parameters of its polymorphic type before it is seen from `prefix`.
    pub fn own_params_info(&mut self, prefix: TypeId, m: SymbolId) -> TypeId {
        let own = self.type_params(m);
        let owner = self.symbol(m).owner.filter(|&o| self.symbol(o).kind == Kind::Class);
        let Some(owner) = owner.filter(|_| !own.is_empty()) else { return self.own_member_info(prefix, m) };
        let mut info = self.info(m);
        let mut offset = 0;
        for (binder, n) in self.poly_binders(info) {
            info = self.type_params_as_refs(info, own.get(offset..offset + n).unwrap_or_default(), binder);
            offset += n;
        }
        self.as_seen_from(info, prefix, owner)
    }

    /// `t` with references to the symbols of type parameters `params` made references to the
    /// parameters of `binder`.
    pub fn type_params_as_refs(&mut self, t: TypeId, params: &[SymbolId], binder: Binder) -> TypeId {
        self.map_type(t, &mut |u, x| {
            let Some((None, s)) = u.sym_ref(x) else { return None };
            params.iter().position(|&p| p == s).map(|i| u.intern_type(Type::Param(binder, i as u32)))
        })
    }

    /// The value parameter clauses of method type `t`: whether each is implicit, and its
    /// parameters' types.
    pub fn param_clauses(&self, mut t: TypeId) -> Vec<(bool, Vec<TypeId>)> {
        let mut out = Vec::new();
        loop {
            match *self.ty(t) {
                Type::Poly { result, .. } => t = result,
                Type::Method { params, result, implicit, .. } => {
                    out.push((implicit, self.params_of(params).iter().map(|(_, p)| *p).collect()));
                    t = result;
                }
                _ => return out,
            }
        }
    }
}
