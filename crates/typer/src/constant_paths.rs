// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/FirstTransform.scala
//! References that are replaced by a constant (dotty's `constToLiteral`).

use crate::tpd::{TNodeId, Tpd, Tree as T};
use tasty::tags::{FINAL, INLINE, LAZY, MUTABLE};
use tasty::{Kind, MAX_STEPS, Type, Universe};

/// Tells whether `t` is a stable path to a value of a constant type, as `o.x` with `val x: 5 = 5`:
/// it is no forward reference and needs no super accessor. One through lazy values counts only if the value is `final` or `inline`.
pub fn is_constant_path(tpd: &Tpd, u: &mut Universe, t: TNodeId) -> bool {
    let inlined = tpd.sym(t).is_some_and(|s| {
        let flags = u.symbol(s).flags;
        flags.has(FINAL) || flags.has(INLINE)
    });
    is_stable_path(tpd, u, t, inlined) && has_constant_type(tpd, u, t)
}

/// Tells whether the type of reference `t`, or that of the value it refers to, is a constant.
fn has_constant_type(tpd: &Tpd, u: &mut Universe, t: TNodeId) -> bool {
    let mut tpe = tpd.tpe(t);
    for _ in 0..MAX_STEPS {
        tpe = u.dealias(tpe);
        match *u.ty(tpe) {
            Type::Constant(..) | Type::Str(_) => return true,
            Type::Sym(..) | Type::TermRef(..) => {
                let Some(underlying) = u.widen_once(tpe) else { return false };
                tpe = underlying;
            }
            _ => return false,
        }
    }
    false
}

/// Tells whether `t` is a path of objects, packages, parameters and values that are no variables,
/// nor `lazy` unless `lazily`.
fn is_stable_path(tpd: &Tpd, u: &Universe, t: TNodeId, lazily: bool) -> bool {
    let stable = tpd.sym(t).is_some_and(|s| {
        let s = u.symbol(s);
        let kind = matches!(s.kind, Kind::Val | Kind::Param | Kind::Package);
        kind && !s.flags.has(MUTABLE) && (lazily || !s.flags.has(LAZY))
    });
    match *tpd.tree(t) {
        T::This { .. } | T::Super { .. } => true,
        T::Ident { .. } => stable,
        T::Select { qualifier, .. } => stable && is_stable_path(tpd, u, qualifier, lazily),
        _ => false,
    }
}
