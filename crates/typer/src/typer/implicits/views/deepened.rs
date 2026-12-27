// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Narrowing ambiguous conversions by what is expected of the member they give (dotty's
//! `deepenProto` after an ambiguous search in `inferImplicit`).

use super::super::super::overloads::{ArgMatch, has_member, normalized_compatible};
use super::super::super::{Pt, Typer};
use super::super::candidates::Candidate;
use super::super::ranking::most_specific;
use super::{Goal, ViewSearch};
use syntax::names::Name;
use tasty::{SymbolId, TypeId};

impl ViewSearch<'_> {
    /// Tells whether several conversions were `found` and none is most specific.
    pub fn is_ambiguous(&self, t: &mut Typer<'_>, found: &[Candidate]) -> bool {
        found.len() > 1 && most_specific(t, found, self.ctx).is_none()
    }

    /// Narrows ambiguous conversions `found` by the use of the member the goal names:
    ///
    /// - a call, as `x.plus(1)`: to those whose member applies to the arguments (`applying`), then
    ///   to those whose result has the member selected of the call, as `y` of `x.plus(1).y`;
    /// - a selection, as `List(1).asJava.size`, where `SeqHasAsJava` and
    ///   `enrichAsJavaIntUnaryOperator` both give an `asJava`: to those whose member has a `size`;
    /// - a value of an expected type, as `val l: java.util.List[Int] = List(1).asJava`: to those
    ///   whose member conforms to it.
    ///
    /// Keeps `found` when that is unknown for a conversion, or fits none for an expected type.
    pub fn deepened(&self, t: &mut Typer<'_>, found: Vec<Candidate>) -> Vec<Candidate> {
        match self.goal {
            Goal::Call(name, proto) => {
                let applying = self.applying(t, found, name, proto);
                if !self.is_ambiguous(t, &applying) {
                    return applying;
                }
                match (t.protos[proto].member, t.protos[proto].pt) {
                    (Some(member), _) => self.selecting(t, applying, name, member),
                    (None, Pt::Type(pt)) => self.conforming(t, applying, name, pt),
                    _ => applying,
                }
            }
            Goal::Selected(name, member) => self.selecting(t, found, name, member),
            Goal::Typed(name, pt) => self.conforming(t, found, name, pt),
            Goal::Member(_) | Goal::Applied(..) | Goal::Conform(_) => found,
        }
    }

    /// Narrows `found` to the conversions whose result's member `name`, or its result if the goal
    /// calls it, conforms to `pt`, also without what the scope of the conversion does not know, as
    /// that `X` is `Int` in a case for `def foo: Int`; keeps `found` if none does.
    fn conforming(&self, t: &mut Typer<'_>, found: Vec<Candidate>, name: &str, pt: TypeId) -> Vec<Candidate> {
        let conforms = |t: &mut Typer<'_>, c, m, tpe| {
            let compatible =
                |t: &mut Typer<'_>| normalized_compatible(t, (m, tpe), Pt::Type(pt), false, self.ctx).ok();
            Some(compatible(t)? && !t.fits_by_unseen_relations(c, |t| compatible(t) == Some(true)))
        };
        self.offering(t, &found, name, conforms).filter(|f| !f.is_empty()).unwrap_or(found)
    }

    /// Narrows `found` to the conversions whose result's member `name`, or its result if the goal
    /// calls it, has the member `selected`; where several remain, to those where that member
    /// applies to the arguments of its call `expected`.
    fn selecting(
        &self,
        t: &mut Typer<'_>,
        found: Vec<Candidate>,
        name: &str,
        (selected, expected): (Name, Pt),
    ) -> Vec<Candidate> {
        let selected = t.text(selected).to_owned();
        let has =
            |t: &mut Typer<'_>, _, m, tpe| has_member(t, (m, tpe), &selected, None, false, self.ctx).ok();
        let Some(named) = self.offering(t, &found, name, has) else { return found };

        let Pt::Fun(proto) = expected else { return named };
        if !self.is_ambiguous(t, &named) {
            return named;
        }
        let Some(args) = t.explored_arg_types(proto) else { return named };
        let applies = |t: &mut Typer<'_>, _, m, tpe| {
            has_member(t, (m, tpe), &selected, Some((proto, &args)), false, self.ctx).ok()
        };
        self.offering(t, &named, name, applies).unwrap_or(named)
    }

    /// Finds the conversions of `found` whose result has a member `name` that `fits` accepts by
    /// the conversion, its symbol and type, if the goal calls it one that applies to the arguments, by the type of
    /// its result; `None` if that is unknown for one of them, as for a called value.
    fn offering(
        &self,
        t: &mut Typer<'_>,
        found: &[Candidate],
        name: &str,
        fits: impl Fn(&mut Typer<'_>, Candidate, SymbolId, TypeId) -> Option<bool>,
    ) -> Option<Vec<Candidate>> {
        let args = match self.goal {
            Goal::Call(_, proto) => Some(t.explored_arg_types(proto)?),
            _ => None,
        };
        let mut offering = Vec::new();
        for &c in found {
            let tried = t.explored(|t| {
                let q = self.try_conversion(t, c, false).ok()?;
                let prefix = t.tpd.tpe(q);
                t.type_members(prefix, name).into_iter().try_fold(false, |any, m| {
                    let tpe = t.ref_type(Some(prefix), m);
                    let info = t.method_info(tpe).unwrap_or(tpe);
                    let Some(args) = &args else { return Some(any | fits(t, c, m, info)?) };
                    if !t.applicable(m, Some(prefix), args, false, ArgMatch::Compatible, self.ctx)? {
                        return Some(any);
                    }
                    let instance = t.poly_instance(info, m, false);
                    let result = t.u.method(instance).map(|m| m.result)?;
                    Some(any | fits(t, c, m, result)?)
                })
            });
            if tried.result.filter(|_| tried.clean)? {
                offering.push(c);
            }
        }
        Some(offering)
    }
}
