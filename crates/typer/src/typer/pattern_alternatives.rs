// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Pattern alternatives `p1 | p2 | ...` (dotty's `typedAlternative`).

use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{List, NodeId};
use tasty::{ANY, GadtChanges, NOTHING, SymbolId, TypeId};

/// The bounds of `p` in GADT state `c`, its instance twice if it has one, and the symbols it is
/// ordered below; `Nothing`, `Any` and none if `c` does not constrain `p`.
fn bounds(c: &GadtChanges, p: SymbolId) -> ((TypeId, TypeId), &[SymbolId]) {
    match c.entry(p) {
        Some(e) => (e.instance.map_or((e.lo, e.hi), |i| (i, i)), &e.upper),
        None => ((NOTHING, ANY), &[]),
    }
}

impl Typer<'_> {
    /// Pattern `p1 | p2 | ...` against a value of type `pt`, each alternative typed with the GADT
    /// bounds before the pattern; keeps the bounds of the alternative whose bounds all others
    /// imply, else the bounds before (dotty's `typedAlternative`).
    pub fn typed_alternative(&mut self, id: NodeId, trees: List, pt: Pt, ctx: Ctx) -> TNodeId {
        let ids = self.ast.items(trees).to_vec();
        let mark = self.u.gadt().mark();
        let mut pre: Vec<SymbolId> = self.u.gadt().symbols().collect();
        let mut narrowings = Vec::new();
        let mut typed = Vec::new();
        let component = self.pattern.component.take();
        for &t in &ids {
            self.pattern.component = component;
            typed.push(self.typed(t, pt, ctx));
            narrowings.push(self.gadt.undo_since(self.u, mark));
        }
        for s in narrowings.iter().flatten().flat_map(GadtChanges::symbols).collect::<Vec<_>>() {
            if !pre.contains(&s) && !self.u.is_pattern_bound(s) {
                pre.push(s);
            }
        }

        if let Some(Some(changes)) = self.necessary_gadt_constraint(narrowings, &pre) {
            self.u.gadt_mut().redo(changes);
        }
        if typed.iter().any(|&t| self.binds_variable(t)) {
            return self.unsupported(id, "variable in an alternative");
        }
        let tpe = typed.iter().fold(NOTHING, |acc, &t| {
            let t = self.tpd.tpe(t);
            self.u.lub(acc, t)
        });
        let trees = self.tpd.list(&typed);
        let span = self.ast.span(id);
        self.tpd.node(T::Alternative { trees }, span, Some(tpe), None)
    }

    /// The weakest of the GADT states `constrs` the alternatives left, `None` (no change) standing
    /// for the state before, if each other one implies it; `None` if two are unrelated (dotty's
    /// `necessaryGadtConstraint`).
    fn necessary_gadt_constraint(
        &mut self,
        constrs: Vec<Option<GadtChanges>>,
        pre: &[SymbolId],
    ) -> Option<Option<GadtChanges>> {
        let mut constrs = constrs.into_iter();
        let mut weakest = constrs.next()?;
        for c in constrs {
            if self.subsumes(weakest.as_ref(), c.as_ref(), pre) {
                weakest = c;
            } else if !self.subsumes(c.as_ref(), weakest.as_ref(), pre) {
                return None;
            }
        }
        Some(weakest)
    }

    /// Whether GADT state `c1` implies `c2` on the symbols `pre` other than pattern-bound ones:
    /// each ordered below what `c2` orders it below, its bounds within those of `c2` (dotty's
    /// `subsumes`).
    fn subsumes(&mut self, c1: Option<&GadtChanges>, c2: Option<&GadtChanges>, pre: &[SymbolId]) -> bool {
        let Some(c2) = c2 else { return true };
        let Some(c1) = c1 else { return false };
        pre.iter().all(|&p| {
            let ((lo1, hi1), upper1) = bounds(c1, p);
            let ((lo2, hi2), upper2) = bounds(c2, p);
            upper2.iter().all(|q| upper1.contains(q))
                && self.u.is_subtype(lo2, lo1)
                && self.u.is_subtype(hi1, hi2)
        })
    }

    /// Whether pattern `t` or a pattern inside it binds a variable, a wildcard type argument's
    /// type aside.
    fn binds_variable(&self, t: TNodeId) -> bool {
        self.tpd.exists(t, |t| {
            matches!(self.tpd.tree(t), T::Bind { name, .. } if !name.is_type || !self.tpd.span(t).is_synthetic())
        })
    }
}
