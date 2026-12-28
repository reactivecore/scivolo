//! The paths that stand for the `this` of a class.

use super::{SymbolId, Universe};
use crate::types::{Type, TypeId};

/// How many types `Universe::is_this_behind` follows from a path to a `this`.
const MAX_THIS_STEPS: usize = 16;

impl Universe {
    /// Determines whether path `t` is the `this` of class `owner` or has a type below it:
    /// `this.type` itself, an intersection with it or a refinement of it, as `p` for
    /// `val p: C & this.type`, also through other values, aliases and upper bounds.
    pub fn is_this_behind(&mut self, t: TypeId, owner: SymbolId) -> bool {
        self.is_this_within(t, owner, MAX_THIS_STEPS)
    }

    /// Determines what `is_this_behind` does in `steps` steps at most.
    fn is_this_within(&mut self, t: TypeId, owner: SymbolId, steps: usize) -> bool {
        let Some(steps) = steps.checked_sub(1) else { return false };
        let t = self.dealias(t);
        let next = match *self.ty(t) {
            Type::This(class) => return self.class_symbol(class) == Some(owner),
            Type::And(a, b) => {
                return self.is_this_within(a, owner, steps) || self.is_this_within(b, owner, steps);
            }
            Type::Refined(parent, ..) | Type::Rec(_, parent) | Type::Annotated(parent, _) => Some(parent),
            Type::Sym(p, s) if !self.symbol(s).kind.is_term() => self.bound_above(p, s),
            Type::TypeRef(p, _) => self.resolve_ref(t).and_then(|s| self.bound_above(Some(p), s)),
            Type::Sym(..) | Type::TermRef(..) | Type::Skolem(..) => self.widen_once(t),
            _ => None,
        };
        next.is_some_and(|n| self.is_this_within(n, owner, steps))
    }

    /// Determines the upper bound of abstract type `s` referred to through `prefix`.
    fn bound_above(&mut self, prefix: Option<TypeId>, s: SymbolId) -> Option<TypeId> {
        let info = self.named_info(prefix, s);
        self.bounds(info).map(|(_, hi)| hi)
    }
}
