// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//! Avoidance in the arguments of applied classes and in class type parameters selected on a
//! local value.

use super::super::levels::LOCAL_REF_DEPTH;
use super::super::unify::meet;
use super::super::{At, Constraint};
use names::nme;
use tasty::tags::PRIVATE;
use tasty::{NOTHING, SymbolId, Type, TypeId, TypeList, Universe};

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

/// Determines the bounds of class type parameter `p` selected on `pre` (dotty's `argDenot`): the
/// argument `pre`'s type gives it from both sides, or a wildcard argument's bounds intersected
/// with those `p` declares (dotty's `TypeBounds.&`); for a parameter of a JDK class, the upper
/// bound `Any` javalib declares is the class file's `<FromJavaObject>`. Declared bounds that
/// refer to a parameter of `p`'s class (`B <: List[A]`, `E <: Enum[E]`) are not used, as dotty
/// avoids them. For `s: Supplier[?]`, `s.T` is bounded by `<FromJavaObject>`.
pub fn class_param_bounds(u: &mut Universe, pre: TypeId, p: SymbolId) -> Option<(TypeId, TypeId)> {
    let selected = u.intern_type(Type::Sym(Some(pre), p));
    let arg = crate::typer::seen_from::class_param_arg(u, selected)?;
    let Some((lo, hi)) = u.bounds(arg) else { return Some((arg, arg)) };

    let info = u.info(p);
    let declared = u.bounds(info).filter(|&(plo, phi)| !refers_to_class_params(u, p, plo, phi));
    let Some((plo, phi)) = declared else { return Some((lo, hi)) };
    let from_java_object = u.defn().from_java_object;
    let phi = if u.referenced(phi) == Some(from_java_object) { phi } else { u.dealias(phi) };
    let phi = u.java_param_upper(p, phi);

    if u.is_subtype(lo, plo) && u.is_subtype(phi, hi) {
        return Some((plo, phi));
    }
    if u.is_subtype(plo, lo) && u.is_subtype(hi, phi) {
        return Some((lo, hi));
    }
    let nothing = u.defn().nothing;
    let lo = if u.referenced(plo) == Some(nothing) || plo == NOTHING { lo } else { u.lub(lo, plo) };
    Some((lo, meet(u, hi, phi)))
}

/// Tells whether bound `lo` or `hi` of class type parameter `p` refers to a type parameter of
/// `p`'s class.
fn refers_to_class_params(u: &Universe, p: SymbolId, lo: TypeId, hi: TypeId) -> bool {
    let Some(class) = u.symbol(p).owner else { return false };
    let params = u.type_params(class);
    let mut refers = |u: &Universe, part| u.sym_of(part).is_some_and(|s| params.contains(&s));
    u.any_part(lo, &mut refers) || u.any_part(hi, &mut refers)
}

/// Whether class `c` declares a member other than its constructor and private ones.
pub fn declares_members(u: &Universe, c: SymbolId) -> bool {
    u.symbol(c).decls.iter().any(|&d| {
        let s = u.symbol(d);
        s.name != nme::CONSTRUCTOR && !s.flags.has(PRIVATE)
    })
}
