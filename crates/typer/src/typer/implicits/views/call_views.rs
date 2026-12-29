// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Conversions of a qualifier whose member is applied: those whose member applies to the
//! arguments and fits the expected result (dotty's `SelectionProto.isMatchedBy` with a
//! `FunProto` member prototype).

use super::super::super::{Pt, Typer};
use super::super::candidates::Candidate;
use super::super::divergence::THROUGH_CONVERSION;
use super::super::ranking::most_specific;
use super::member_fits::{member_applies, member_fits};
use super::{Goal, ViewProto, ViewSearch};
use crate::tpd::TNodeId;

impl ViewSearch<'_> {
    /// Narrows ambiguous conversions `found` to those whose result's member `name` applies to the
    /// arguments of call `proto` and fits its expected result, as for `x.plus(1)` when two
    /// conversions give a `plus` (dotty's `deepenProto` after an ambiguous search); keeps `found`
    /// when an argument defines a class or has no type without an expected one, or when that is
    /// unknown for a conversion.
    pub fn applying(
        &self,
        t: &mut Typer<'_>,
        found: Vec<Candidate>,
        name: &str,
        proto: usize,
    ) -> Vec<Candidate> {
        let Some(args) = t.explored_arg_types(proto) else { return found };
        let result = match t.protos[proto].pt {
            Pt::Type(pt) => Some(pt),
            _ => None,
        };
        let view_proto = t.applied_view_proto(proto, args, true);
        let member = ViewSearch::new(self.tree, Goal::Applied(name, &view_proto), self.ctx);
        let mut applying = Vec::new();
        for &c in &found {
            let tried = t.explored(|t| {
                let q = member.try_conversion(t, c).ok()?;
                member_fits(t, (c, q), name, &view_proto, result, self.ctx)
            });
            match tried.result {
                None => return found,
                Some(true) if tried.clean => applying.push(c),
                Some(_) => {}
            }
        }
        applying
    }

    /// Narrows ambiguous conversions `found` to those whose result's member `name` applies to
    /// the argument types of `proto`, as for `n % total` with `n: Long` and `total: BigInt`, where
    /// `long2float` and `long2double` both give a `%` that takes no `BigInt`; keeps `found` when
    /// that is unknown for a conversion.
    pub fn applying_to(
        &self,
        t: &mut Typer<'_>,
        found: Vec<Candidate>,
        name: &str,
        proto: &ViewProto,
    ) -> Vec<Candidate> {
        let mut applying = Vec::new();
        for &c in &found {
            let tried = t.explored(|t| {
                let q = self.try_conversion(t, c);
                q.is_ok_and(|q| member_applies(t, q, name, proto, self.ctx))
            });
            if !tried.clean {
                return found;
            }
            if tried.result {
                applying.push(c);
            }
        }
        applying
    }

    /// Converts the tree to have a member `name` by the most specific conversion of the implicit
    /// scopes of the argument types of `proto` that gives it one, as `1 + big` by `int2bigInt`, not
    /// `long2bigInt` (the scope of dotty's `SelectionProto` of a
    /// `FunProto`).
    pub fn arg_scope_view(&self, t: &mut Typer<'_>, name: &str, proto: &ViewProto) -> Option<TNodeId> {
        let mut candidates = Vec::new();
        for &a in proto.arg_types() {
            for c in t.implicit_scope(a).ok()? {
                if !candidates.contains(&c) {
                    candidates.push(c);
                }
            }
        }
        let eligibility = self.eligibility(t);
        let mut fitting = Vec::new();
        for c in candidates {
            if !eligibility.candidate_kind(t, c).fits {
                continue;
            }
            let tried = t.explored(|t| match self.try_conversion(t, c) {
                Ok(q) => Ok(member_applies(t, q, name, proto, self.ctx)),
                Err(THROUGH_CONVERSION) => Err(THROUGH_CONVERSION),
                Err(_) => Ok(false),
            });
            let fits = match tried.result {
                Ok(fits) => fits,
                Err(what) => {
                    t.unsupported_at(t.tpd.span(self.tree), what);
                    return None;
                }
            };
            if fits && tried.clean {
                fitting.push(c);
            }
        }
        let c = most_specific(t, &fitting, self.ctx)?;
        self.try_conversion(t, c).ok()
    }
}
