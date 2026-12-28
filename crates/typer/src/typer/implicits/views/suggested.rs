// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ImportSuggestions.scala
//! The objects' members that dotty may suggest to import for a missing member.

use super::super::super::Typer;
use super::super::super::widening::is_numeric;
use super::Goal;
use super::fallback::receiver_type;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// Tells whether dotty may suggest to import an extension method or conversion that gives
    /// `qual`, of class `class`, a term member `name` (`importSuggestionAddendum`): an object
    /// `any_root_member` searches has one whose first parameter may take `qual`, unlike
    /// `scala.IArray.++` for the `1` of `1 ++ 1`.
    pub fn may_suggest_import(&mut self, qual: TNodeId, class: SymbolId, name: &str, ctx: Ctx) -> bool {
        let tpe = self.tpd.tpe(qual);
        let from = self.u.widen(tpe);
        self.any_root_member(ctx, |t, d| {
            t.may_view(d, class, Goal::Member(name)) && !t.receiver_misses(d, from)
        })
    }

    /// Tells whether the first parameter of `m`, an extension method or conversion of an object,
    /// cannot take a value of type `from`; `false` where that is not certain, and for a numeric
    /// type, to which `from` may widen.
    fn receiver_misses(&mut self, m: SymbolId, from: TypeId) -> bool {
        self.complete(m);
        let Some(owner) = self.u.symbol(m).owner.filter(|&o| self.u.is_module_class(o)) else { return false };
        let class = crate::defn::type_ref(self.u, owner);
        let prefix = self.types().module_ref(class);
        let (fits, clean, _) = self.speculatively(|t| {
            let tpe = t.ref_type(Some(prefix), m);
            let info = t.method_info(tpe).unwrap_or(tpe);
            let receiver = receiver_type(t, m, info)?;
            let numeric = t.u.class_symbol(receiver).is_some_and(|c| is_numeric(&t.u.full_name(c)));
            Some(numeric || t.conforms(from, receiver))
        });
        clean && fits == Some(false)
    }
}
