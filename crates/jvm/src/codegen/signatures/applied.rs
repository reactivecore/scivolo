// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/GenericSignatures.scala
//! Type parameters in a signature: by name, applied higher-kinded method type parameters (dotty's
//! `resolveAppliedType`), and erasure with the method type parameters in scope bounded.

use super::{Boxing, Sig};
use tasty::{Binder, Erased, Kind, SymbolId, Type, TypeId};

/// What an applied method type parameter stands for in a signature.
enum Applied {
    /// Its bound, a type lambda, applied to the arguments.
    Resolved(TypeId),
    /// The parameter itself, its bound being no type lambda.
    Param(String),
    /// Its erasure, the applied bound referring to the parameter again.
    Erased,
}

impl Sig<'_> {
    /// Appends `t`, `tycon[args]`, if `tycon` is a method type parameter in scope: its bound
    /// applied if that is a reference, else by name or erased; whether it did.
    pub fn applied_param_ref(&mut self, t: TypeId, tycon: TypeId, args: &[TypeId], boxing: Boxing) -> bool {
        match self.applied_param(tycon, args) {
            Some(Applied::Resolved(r)) => {
                let r = self.u.dealias_opaque(r);
                match *self.u.ty(r) {
                    Type::Sym(..) | Type::TypeRef(..) | Type::Applied(..) | Type::Param(..) => {
                        self.jsig(r, false, boxing)
                    }
                    _ => self.erased(t, boxing),
                }
            }
            Some(Applied::Param(name)) => self.out.push_str(&format!("T{name};")),
            Some(Applied::Erased) => self.erased(t, boxing),
            None => return false,
        }
        true
    }

    /// `tycon[args]`, if `tycon` is a method type parameter in scope.
    fn applied_param(&mut self, tycon: TypeId, args: &[TypeId]) -> Option<Applied> {
        let (name, bounds) = match self.u.param_ref(tycon) {
            Some((b, i)) => self.poly_param(b, i)?,
            None => {
                let p = self.type_param(tycon)?;
                self.method_param(p)?
            }
        };
        let hi = self.u.bounds(bounds).map_or(bounds, |(_, hi)| hi);
        let Some(lambda) = self.u.lambda(hi) else { return Some(Applied::Param(name)) };
        let (binder, names, result) = (lambda.binder, lambda.names(), lambda.result);
        let t = self.u.subst(result, binder, &names, args);
        let recursive = self.u.any_part(t, &mut |_, x| x == tycon);
        Some(if recursive { Applied::Erased } else { Applied::Resolved(t) })
    }

    /// The name, fresh if renamed, and bounds of method type parameter `p` in scope, which a
    /// method of TASTy refers to by its symbol.
    pub fn method_param(&mut self, p: SymbolId) -> Option<(String, TypeId)> {
        let owner = self.u.symbol(p).owner?;
        if self.u.symbol(owner).kind != Kind::Def {
            return None;
        }
        let mut name = tasty::encode(&self.u.symbol(p).name);
        if let Some((_, fresh)) = self.renamed.iter().find(|r| r.0 == name) {
            name = fresh.clone();
        }
        self.poly.iter().rev().flat_map(|(_, ps)| ps).find(|q| q.0 == name).cloned()
    }

    /// Turns the bounds `b` of a higher-kinded type parameter as TASTy has them, a type lambda
    /// over bounds, into bounds over type lambdas; other bounds stay.
    pub fn param_bounds(&mut self, b: TypeId) -> TypeId {
        let Type::Lambda { binder, params, result } = *self.u.ty(b) else { return b };
        let Some((lo, hi)) = self.u.bounds(result) else { return b };
        let lo = self.u.intern_type(Type::Lambda { binder, params, result: lo });
        let hi = self.u.intern_type(Type::Lambda { binder, params, result: hi });
        self.u.intern_type(Type::Bounds(lo, hi))
    }

    /// The name and bounds of method type parameter `i` of `binder`, if in scope.
    pub fn poly_param(&self, binder: Binder, i: u32) -> Option<(String, TypeId)> {
        let (_, params) = self.poly.iter().find(|p| p.0 == binder)?;
        params.get(i as usize).cloned()
    }

    /// Replaces a reference to a parameter of the method by its bounds in `t`, the parameters in
    /// its upper bound by theirs, also in the parts of a union such as `T | Null` or an
    /// intersection and as the upper bound of a wildcard such as `? <: T`; an application of one
    /// (`F[Int]`) by its upper bound.
    pub fn with_param_bounds(&mut self, t: TypeId) -> TypeId {
        if let Some((_, bounds)) = self.u.param_ref(t).and_then(|(b, i)| self.poly_param(b, i)) {
            let Some((lo, hi)) = self.u.bounds(bounds) else { return bounds };
            let hi = self.upper_bounded(hi);
            return self.u.intern_type(Type::Bounds(lo, hi));
        }
        match *self.u.ty(t) {
            Type::Or(a, b, soft) => {
                let (a, b) = (self.with_param_bounds(a), self.with_param_bounds(b));
                self.u.intern_type(Type::Or(a, b, soft))
            }
            Type::And(a, b) => {
                let (a, b) = (self.with_param_bounds(a), self.with_param_bounds(b));
                self.u.intern_type(Type::And(a, b))
            }
            Type::Bounds(lo, hi) => {
                let hi = self.with_param_bounds(hi);
                let hi = self.u.bounds(hi).map_or(hi, |(_, hi)| hi);
                self.u.intern_type(Type::Bounds(lo, hi))
            }
            Type::Applied(tycon, _) if self.u.param_ref(tycon).is_some() => self.upper_bounded(t),
            _ => t,
        }
    }

    /// The type parameter `t` refers to, if it appears in the signature by name.
    pub fn type_param(&mut self, t: TypeId) -> Option<SymbolId> {
        let s = match *self.u.ty(t) {
            Type::Sym(_, s) => s,
            Type::TypeRef(..) => self.u.resolve_ref(t)?,
            _ => return None,
        };
        let owner = self.u.symbol(s).owner?;
        if self.u.symbol(s).kind != Kind::TypeParam
            || self.u.symbol(owner).kind.is_type() && !self.u.is_class(owner)
        {
            return None;
        }
        let mut o = Some(s);
        while let Some(x) = o {
            if self.tops.contains(&x) || x == self.sym0 || x == self.origin || Some(x) == self.extended {
                return Some(s);
            }
            o = self.u.owner_before_lifting(x);
        }
        None
    }

    /// Appends the erasure of `t`, the method type parameters in scope replaced by their bounds.
    pub fn erased(&mut self, t: TypeId, boxing: Boxing) {
        let t = self.upper_bounded(t);
        let e = self.u.erase(t);
        self.erased_sig(&e, boxing);
    }

    /// Replaces the method type parameters in scope by their upper bounds in `t`.
    pub fn upper_bounded(&mut self, t: TypeId) -> TypeId {
        let bounds: Vec<(Binder, Vec<TypeId>)> =
            self.poly.iter().map(|(b, ps)| (*b, ps.iter().map(|p| p.1).collect())).collect();
        self.u.upper_bound(t, &bounds)
    }

    /// Whether a method type parameter of `bounds` erases to a primitive, also through a value
    /// class or through other method type parameters, and so appears by its erasure.
    pub fn primitive_bound(&mut self, bounds: TypeId) -> bool {
        let hi = self.u.bounds(bounds).map_or(bounds, |(_, hi)| hi);
        let hi = self.upper_bounded(hi);
        match self.u.erase_value(hi) {
            Erased::Value(_, e) => matches!(*e, Erased::Prim(_)),
            e => matches!(e, Erased::Prim(_)),
        }
    }
}
