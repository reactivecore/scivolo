// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The types of members as seen from a prefix.

use super::{Kind, SymbolId, Universe};
use crate::types::TypeId;

impl Universe {
    /// The type of member `m` of `prefix`; a joint member of an intersection, its joint type.
    pub fn member_info(&mut self, prefix: TypeId, m: SymbolId) -> TypeId {
        self.joint_info(prefix, m).unwrap_or_else(|| self.own_member_info(prefix, m))
    }

    /// The type of member `m` of `prefix` that `m` declares; the `apply` of a dependent function
    /// type, or a term member a refinement narrows, the one its refinement gives; a type member,
    /// its info met with a refinement's.
    pub fn own_member_info(&mut self, prefix: TypeId, m: SymbolId) -> TypeId {
        let compute = |u: &mut Self| u.seen_member_info(prefix, m);
        super::context_memo::remembered(self, |u| &mut u.member_infos, (prefix, m), compute)
    }

    fn seen_member_info(&mut self, prefix: TypeId, m: SymbolId) -> TypeId {
        let info = self.info(m);
        match self.symbol(m).owner {
            Some(owner) if self.symbol(owner).kind == Kind::Class => {
                if let Some(refined) = self.dependent_refinement(prefix, m) {
                    return refined;
                }
                let seen = self.as_seen_from(info, prefix, owner);
                if self.symbol(m).kind.is_term()
                    && let Some(refined) = self.narrowing_refinement(prefix, m, seen)
                {
                    return refined;
                }
                match self.symbol(m).kind {
                    Kind::Type => {
                        let own = self.alias_info_seen_from_unstable(seen, prefix);
                        self.refined_unless_cyclic(prefix, m, own)
                    }
                    _ => seen,
                }
            }
            _ => info,
        }
    }

    /// `own`, the info of type member `m` seen from `prefix`, met with a refinement's; `own`
    /// where finding the refinement needs this member of this prefix again (a cyclic reference).
    fn refined_unless_cyclic(&mut self, prefix: TypeId, m: SymbolId, own: TypeId) -> TypeId {
        if self.refining.contains(&(prefix, m)) {
            self.budgets.refinement_cuts += 1;
            return own;
        }
        self.refining.push((prefix, m));
        let met = self.refinement_met(prefix, m, own);
        self.refining.pop();
        met
    }
}
