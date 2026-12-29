// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Choosing among the implicit values that offer an extension method for a selection by the
//! methods (dotty's `disambiguate` of extension candidates).

use super::super::super::{Refusal, Typer};
use super::super::candidates::{Candidate, candidate_ref};
use super::super::ranking::compare;
use super::ViewSearch;
use super::fallback::receiver_clause;
use super::view_kinds::extension_members;
use crate::tpd::TNodeId;
use tasty::{SymbolId, Type, TypeId};

const AMBIGUOUS: Refusal = Refusal::gap("ambiguous extension methods of implicit values");

impl ViewSearch<'_> {
    /// Tells whether the extension method `name` of `container`, applied to the tree, gives a value
    /// that conforms to `pt`, as `given a: A` with `extension (i: Int) def f: String` does for
    /// `val s: String = 1.f`; refused where it takes more arguments or is overloaded.
    pub fn extension_result_fits(
        &self,
        t: &mut Typer<'_>,
        container: TNodeId,
        name: &str,
        pt: TypeId,
    ) -> Result<bool, Refusal> {
        let (value, from) = (t.tpd.tpe(container), t.tpd.tpe(self.tree));
        let from = t.u.widen(from);
        let [m] = extension_members(t, value, name)?[..] else { return Err(AMBIGUOUS) };
        let (fits, clean) = t.speculatively(|t| {
            let tpe = t.ref_type(Some(value), m);
            let info = t.method_info(tpe).unwrap_or(tpe);
            let clause = receiver_clause(t, m, info)?;
            let result = clause.rest?;
            if !t.conforms(from, clause.receiver) {
                return Some(false);
            }
            let result = t.strip_implicit_clauses(result, m).0;
            let method = matches!(t.u.ty(result), Type::Method { .. } | Type::Poly { .. });
            (!method).then(|| t.conforms(result, pt))
        });
        fits.filter(|_| clean).ok_or(AMBIGUOUS)
    }

    /// Compares containers `a` and `b` by their extension methods the goal names: 1 if that of `a`
    /// ranks above, -1 if below, else 0; refused where one is overloaded.
    pub fn compare_methods(&self, t: &mut Typer<'_>, a: Candidate, b: Candidate) -> Result<i32, Refusal> {
        let (rank, clean) = t.speculatively(|t| {
            let (a, b) = (self.method_of(t, a)?, self.method_of(t, b)?);
            compare(t, a, b, self.ctx)
        });
        rank.filter(|_| clean).ok_or(AMBIGUOUS)
    }

    /// Finds the one extension method the goal names of container `c`, those overridden in a class
    /// deriving from their owner left out.
    fn method_of(&self, t: &mut Typer<'_>, c: Candidate) -> Option<Candidate> {
        let at = t.tpd.span(self.tree).start_pos();
        let container = candidate_ref(t, c, at, self.ctx).ok()?;
        let container = t.with_type_vars(container).ok()?;
        let tpe = t.tpd.tpe(container);
        let info = t.method_info(tpe).unwrap_or(tpe);
        let value = t.strip_implicit(info);
        let members = extension_members(t, value, self.goal.member()?).ok()?;
        let owner = |t: &Typer<'_>, m: SymbolId| t.u.symbol(m).owner;
        let overridden = |t: &mut Typer<'_>, m| {
            members.iter().any(|&o| match (owner(t, o), owner(t, m)) {
                (Some(x), Some(y)) => x != y && t.u.derives_from(x, y),
                _ => false,
            })
        };
        let kept: Vec<SymbolId> = members.iter().copied().filter(|&m| !overridden(t, m)).collect();
        let [m] = kept[..] else { return None };
        Some(Candidate::new(m, Some(value)))
    }
}
