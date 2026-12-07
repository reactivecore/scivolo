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
    /// Applied class `tycon[args]` at variance `v` with its arguments avoided: an invariant
    /// argument by the wildcard of its avoided bounds where covariant, the others at their
    /// parameter's variance. `None` if `tycon` refers to a local symbol.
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
            if pv == 0 && self.refers_to_local(u, a, at, LOCAL_REF_DEPTH) {
                let (bounds, wildcard) = match u.bounds(a) {
                    Some(bounds) => (bounds, true),
                    None => ((a, a), false),
                };
                let lo = self.avoided(u, bounds.0, at, -1)?;
                let hi = self.avoided(u, bounds.1, at, 1)?;
                match (wildcard, lo == hi) {
                    (false, true) => out.push(lo),
                    (false, false) if v <= 0 => return None,
                    _ => out.push(u.intern_type(Type::Bounds(lo, hi))),
                }
                continue;
            }
            out.push(self.avoided(u, a, at, v * i32::from(pv))?);
        }
        Some(u.intern_applied(tycon, &out))
    }
}

/// Determines the bounds of class type parameter `p` selected on `pre` (dotty's `argDenot`): the
/// argument `pre`'s type gives it from both sides, or a wildcard argument's bounds met with those
/// `p` declares, rebased on `pre`; for a parameter of a JDK class, the upper bound `Any`
/// javalib declares is the class file's `<FromJavaObject>`. For `s: Supplier[?]`, `s.T` is
/// bounded by `<FromJavaObject>`.
pub fn class_param_bounds(u: &mut Universe, pre: TypeId, p: SymbolId) -> Option<(TypeId, TypeId)> {
    let selected = u.intern_type(Type::Sym(Some(pre), p));
    let arg = crate::typer::seen_from::class_param_arg(u, selected)?;
    let Some((lo, hi)) = u.bounds(arg) else { return Some((arg, arg)) };

    let info = u.info(p);
    let rebased_bounds =
        u.bounds(info).and_then(|(plo, phi)| Some((rebased(u, pre, p, plo)?, rebased(u, pre, p, phi)?)));
    let Some((plo, phi)) = rebased_bounds else { return Some((lo, hi)) };
    let phi = u.dealias(phi);
    let phi = u.java_param_upper(p, phi);

    let nothing = u.defn().nothing;
    let lo = if u.referenced(plo) == Some(nothing) || plo == NOTHING { lo } else { u.lub(lo, plo) };
    Some((lo, meet(u, hi, phi)))
}

/// Bound `t` of class type parameter `p` with the parameters of `p`'s class replaced by the
/// arguments `pre`'s type gives them (dotty's `rebase` in `argDenot`). `None` if `t` refers to a
/// parameter whose argument is a wildcard, as `E` in `Enum[E <: Enum[E]]` does.
fn rebased(u: &mut Universe, pre: TypeId, p: SymbolId, t: TypeId) -> Option<TypeId> {
    let class = u.symbol(p).owner?;
    let params = u.type_params(class);
    let mut args = Vec::with_capacity(params.len());
    for &q in &params {
        let selected = u.intern_type(Type::Sym(Some(pre), q));
        let arg = crate::typer::seen_from::class_param_arg(u, selected)?;
        args.push(arg);
    }
    let mut wildcard = false;
    let rebased = u.map_type(t, &mut |u, part| {
        let i = params.iter().position(|&q| Some(q) == u.sym_of(part))?;
        wildcard |= u.bounds(args[i]).is_some();
        Some(args[i])
    });
    (!wildcard).then_some(rebased)
}

/// Whether class `c` declares a member other than its constructor and private ones.
pub fn declares_members(u: &Universe, c: SymbolId) -> bool {
    u.symbol(c).decls.iter().any(|&d| {
        let s = u.symbol(d);
        s.name != nme::CONSTRUCTOR && !s.flags.has(PRIVATE)
    })
}
