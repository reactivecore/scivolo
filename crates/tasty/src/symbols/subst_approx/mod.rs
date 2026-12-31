// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Substituters.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala

mod this_ranges;
mod unstable;

use super::{SymbolId, Universe};
use crate::NOTHING;
use crate::approx::{self, Approx};
use crate::types::{Type, TypeId};

/// The class whose type parameters are replaced, and their arguments; or the prefix, not a
/// path, whose term members stand for the range up to their selection on it.
#[derive(Clone, Copy)]
pub struct Subst<'a> {
    class: Option<SymbolId>,
    args: &'a [TypeId],
    unstable: Option<TypeId>,
}

impl Universe {
    /// `t` with the type parameters of class `c` replaced by `args`. A wildcard argument gives
    /// its upper bound where the parameter occurs covariantly, its lower bound contravariantly,
    /// and a wildcard of those bounds as an invariant type argument: the base type `Box[Any]` of
    /// `Sub[?]` for `class Sub[+A] extends Box[A]` (dotty's `substApprox`).
    pub fn subst_approx(&mut self, t: TypeId, c: SymbolId, args: &[TypeId]) -> TypeId {
        let subst = Subst { class: Some(c), args, unstable: None };
        if args.iter().any(|&a| matches!(self.ty(a), Type::Bounds(..))) {
            self.approximated(t, 1, subst).hi()
        } else {
            self.map_type(t, &mut |u, x| match u.class_param(x) {
                Some((owner, i)) if owner == c => args.get(i).copied(),
                _ => None,
            })
        }
    }

    /// Determines the range of alias `alias` of class `c` seen from `prefix`, a union whose sides give a
    /// type parameter in it different arguments: `Int & X` and `Int | X` for `type Y = A` of
    /// `class P[A]` seen from `P[Int] | P[X]`; `None` where `alias` stands for one type.
    pub fn alias_ranged_on_union(
        &mut self,
        alias: TypeId,
        prefix: TypeId,
        c: SymbolId,
    ) -> Option<(TypeId, TypeId)> {
        let widened = self.widen(prefix);
        let base = self.base_type(widened, c).filter(|&b| matches!(self.ty(b), Type::Or(..)))?;
        let args = self.merged_base_args(c, base)?;
        match self.approximated(alias, 0, Subst { class: Some(c), args: &args, unstable: None }) {
            Approx::Range(lo, hi) => Some((lo, hi)),
            Approx::Exact(_) => None,
        }
    }

    /// `t` at variance `v` with the parameters replaced, a range where a wildcard stays open
    /// (dotty's `SubstApproxMap`).
    fn approximated(&mut self, t: TypeId, v: i8, s: Subst<'_>) -> Approx {
        if let Some((owner, i)) = self.class_param(t)
            && s.class == Some(owner)
            && let Some(&arg) = s.args.get(i)
        {
            return approx::arg(self, arg, v);
        }
        let m = &mut |u: &mut Self, x, v| u.approximated(x, v, s);
        match *self.ty(t) {
            Type::Sym(Some(p), _) | Type::TermRef(p, _) if self.selects_on_unstable(t, p, s) => {
                let pre = approx::range(self, Approx::Exact(NOTHING), Approx::Exact(p), v.max(0));
                approx::derived_select(self, t, p, pre, v, m)
            }
            _ => approx::map_over(self, t, v, m),
        }
    }
}
