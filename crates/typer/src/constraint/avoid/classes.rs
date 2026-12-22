// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//! Avoidance in the arguments of applied classes and of local classes.

use super::super::levels::LOCAL_REF_DEPTH;
use super::super::{At, Constraint};
use names::nme;
use tasty::tags::PRIVATE;
use tasty::{SymbolId, Type, TypeId, TypeList, Universe};

impl Constraint {
    /// Makes `bound` the type that local class `c` stands for where a bound avoids it; used for a
    /// class that declares members or has type parameters.
    pub fn set_class_bound(&mut self, c: SymbolId, bound: TypeId) {
        self.class_bounds.insert(c, bound);
    }

    /// Finds the `class_bound` of `tycon` if it is a local class in a method or value that has one.
    pub fn local_class_bound(&self, u: &Universe, tycon: TypeId) -> Option<TypeId> {
        let Type::Sym(_, c) = *u.ty(tycon) else { return None };
        let local = u.symbol(c).kind == tasty::Kind::Class && u.in_method_or_value(c);
        local.then(|| self.class_bounds.get(&c).copied()).flatten()
    }

    /// Applied class `tycon[args]` at variance `v` with its arguments avoided: an invariant
    /// argument by the wildcard of its avoided bounds where covariant, a wildcard argument's bounds
    /// at `v` and its opposite, the others at their parameter's variance. `None` if `tycon` refers
    /// to a local symbol.
    pub fn avoided_class_args(
        &mut self,
        u: &mut Universe,
        tycon: TypeId,
        args: TypeList,
        at: At,
        v: i32,
    ) -> Option<TypeId> {
        let class = u.class_symbol(tycon)?;
        let variances = u.variances(class);
        if variances.len() != u.types_of(args).len() || self.refers_to_local(u, tycon, at, LOCAL_REF_DEPTH) {
            return None;
        }
        let mut out = Vec::with_capacity(variances.len());
        for (i, &pv) in variances.iter().enumerate() {
            let a = u.types_of(args)[i];
            if pv == 0 && self.is_open_var(u, a) {
                out.push(self.avoided(u, a, at, 0)?);
                continue;
            }
            if let Some((lo, hi)) = u.bounds(a) {
                let (lo, hi) = (self.avoided(u, lo, at, -v)?, self.avoided(u, hi, at, v)?);
                out.push(u.intern_type(Type::Bounds(lo, hi)));
                continue;
            }
            if pv == 0 && self.refers_to_local(u, a, at, LOCAL_REF_DEPTH) {
                let (lo, hi) = (self.avoided(u, a, at, -1)?, self.avoided(u, a, at, 1)?);
                match lo == hi {
                    true => out.push(lo),
                    false if v <= 0 => return None,
                    false => out.push(u.intern_type(Type::Bounds(lo, hi))),
                }
                continue;
            }
            out.push(self.avoided(u, a, at, v * i32::from(pv))?);
        }
        Some(u.intern_applied(tycon, &out))
    }
}

/// Whether class `c` declares a member other than its constructor and private ones.
pub fn declares_members(u: &Universe, c: SymbolId) -> bool {
    u.symbol(c).decls.iter().any(|&d| {
        let s = u.symbol(d);
        s.name != nme::CONSTRUCTOR && !s.flags.has(PRIVATE)
    })
}
