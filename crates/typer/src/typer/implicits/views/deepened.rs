// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! How much of the use of the member it gives a view is matched with (dotty's `IgnoredProto` and
//! `deepenProto` after an ambiguous search in `inferImplicit`).

use super::super::super::overloads::{ArgMatch, has_member, normalized_compatible, unknown_param_function};
use super::super::super::{Pt, Typer};
use super::super::candidates::Candidate;
use super::Goal;
use super::member_fits::member_fits;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::names::Name;
use tasty::{SymbolId, TypeId};

/// The parts of a goal beyond the name of its member that a search looks at: none at first, one
/// more each time the search is ambiguous.
pub struct Deepened {
    /// How many parts are looked at.
    level: u32,
    /// The types of the arguments of a called member.
    args: Vec<TypeId>,
    /// Whether a function argument of the called member has no parameter types, so that its members
    /// are matched by the shapes of the arguments, `args` empty.
    shapes: bool,
    /// The types of the arguments of the call of the member selected of that member.
    member_args: Vec<TypeId>,
}

impl Deepened {
    /// Creates the state of a first search.
    pub fn new() -> Self {
        Deepened { level: 0, args: Vec::new(), shapes: false, member_args: Vec::new() }
    }

    /// Tells whether a conversion's result is looked at beyond its members' names.
    pub fn is_deep(&self) -> bool {
        self.level > 0
    }

    /// Tells whether what is expected of the result of a call is looked at.
    pub fn takes_result(&self) -> bool {
        self.level > 1
    }

    /// The types of the arguments looked at.
    pub fn arg_types(&self) -> &[TypeId] {
        &self.args
    }

    /// Looks at one more part of `goal`:
    ///
    /// - of a called member, as in `x.plus(1).y`, the arguments, then the member selected of the
    ///   call or the type expected of it, then the arguments of that member;
    /// - of a member with another one selected, as in `List(1).asJava.size`, the name of that one,
    ///   then its arguments;
    /// - of a value, as in `val l: java.util.List[Int] = List(1).asJava`, the type expected.
    ///
    /// `None` if there is no more, or the type of an argument is unknown.
    pub fn deeper(mut self, t: &mut Typer<'_>, goal: Goal) -> Option<Deepened> {
        self.level += 1;
        let member = match goal {
            Goal::Member(_) | Goal::TypeApplied(_) | Goal::Applied(..) | Goal::Conform(_) => return None,
            Goal::Typed(..) => return (self.level == 1).then_some(self),
            Goal::Selected(_, member) => (1, member),
            Goal::Call(_, proto) if self.level == 1 => {
                let args = &t.protos[proto].args;
                self.shapes = args.iter().any(|&a| unknown_param_function(t, a).is_some());
                if !self.shapes {
                    self.args = t.explored_arg_types(proto)?;
                }
                return Some(self);
            }
            Goal::Call(_, proto) if self.shapes => {
                return (self.level == 2 && matches!(t.protos[proto].pt, Pt::Type(_))).then_some(self);
            }
            Goal::Call(_, proto) => match (t.protos[proto].member, t.protos[proto].pt) {
                (Some(member), _) => (2, member),
                (None, Pt::Type(_)) => return (self.level == 2).then_some(self),
                _ => return None,
            },
        };
        match member {
            (level, _) if level == self.level => Some(self),
            (level, (_, Pt::Fun(proto))) if level + 1 == self.level => {
                self.member_args = t.explored_arg_types(proto)?;
                Some(self)
            }
            _ => None,
        }
    }

    /// Tells whether `q`, the tree converted by `c`, has what is looked at of `goal`; `None` if that
    /// is unknown.
    pub fn fits(
        &self,
        t: &mut Typer<'_>,
        (c, q): (Candidate, TNodeId),
        goal: Goal,
        ctx: Ctx,
    ) -> Option<bool> {
        match goal {
            _ if self.level == 0 => Some(true),
            Goal::Member(_) | Goal::TypeApplied(_) | Goal::Applied(..) | Goal::Conform(_) => Some(true),
            Goal::Typed(name, pt) => self.any_member(t, q, (name, None), ctx, |t, m, tpe| {
                let compatible =
                    |t: &mut Typer<'_>| normalized_compatible(t, (m, tpe), Pt::Type(pt), false, ctx).ok();
                Some(compatible(t)? && !t.fits_by_unseen_relations(c, |t| compatible(t) == Some(true)))
            }),
            Goal::Selected(name, member) => {
                self.any_member(t, q, (name, None), ctx, |t, m, tpe| self.has(t, (m, tpe), (member, 2), ctx))
            }
            Goal::Call(name, proto) if self.shapes => {
                let prefix = t.tpd.tpe(q);
                let members = t.type_members(prefix, name);
                if t.excluded_by_shapes((prefix, &members), proto, ctx) {
                    return Some(false);
                }
                let Pt::Type(pt) = t.protos[proto].pt else { return Some(true) };
                if self.level > 1 { t.lone_result_conforms(q, name, pt) } else { Some(true) }
            }
            Goal::Call(name, proto) => match t.protos[proto].member {
                Some(member) if self.level > 1 => {
                    self.any_member(t, q, (name, Some(&self.args)), ctx, |t, m, tpe| {
                        self.has(t, (m, tpe), (member, 3), ctx)
                    })
                }
                _ => {
                    let view_proto = t.applied_view_proto(proto, self.args.clone(), true);
                    let result = match t.protos[proto].pt {
                        Pt::Type(pt) if self.level > 1 => Some(pt),
                        _ => None,
                    };
                    member_fits(t, (c, q), name, &view_proto, result, ctx)
                }
            },
        }
    }

    /// Tells whether type `tpe` of `m` has the member selected, from level `called` on one that
    /// applies to the arguments of its call.
    fn has(
        &self,
        t: &mut Typer<'_>,
        value: (SymbolId, TypeId),
        ((selected, expected), called): ((Name, Pt), u32),
        ctx: Ctx,
    ) -> Option<bool> {
        let selected = t.text(selected).to_owned();
        let call = match expected {
            Pt::Fun(proto) if self.level >= called => Some((proto, &self.member_args[..])),
            _ => None,
        };
        has_member(t, value, &selected, call, false, ctx).ok()
    }

    /// Tells whether `fits` accepts a member `name` of `q` by its symbol and type, of a call to
    /// arguments of the types given one that applies to them, by the type of its result; `None`
    /// if that is unknown, as for a called value.
    fn any_member(
        &self,
        t: &mut Typer<'_>,
        q: TNodeId,
        (name, args): (&str, Option<&[TypeId]>),
        ctx: Ctx,
        fits: impl Fn(&mut Typer<'_>, SymbolId, TypeId) -> Option<bool>,
    ) -> Option<bool> {
        let prefix = t.tpd.tpe(q);
        t.type_members(prefix, name).into_iter().try_fold(false, |any, m| {
            let tpe = t.ref_type(Some(prefix), m);
            let info = t.method_info(tpe).unwrap_or(tpe);
            let Some(args) = args else { return Some(any | fits(t, m, info)?) };
            if !t.applicable(m, Some(prefix), args, false, ArgMatch::Compatible, ctx)? {
                return Some(any);
            }
            let instance = t.poly_instance(info, m, false);
            let result = t.u.method(instance).map(|m| m.result)?;
            Some(any | fits(t, m, result)?)
        })
    }
}

impl Typer<'_> {
    /// Tells whether the result of the only member `name` of `q`, a method of one clause but for
    /// `using` clauses, conforms to `pt`; `None` where there are several members or it is another one.
    fn lone_result_conforms(&mut self, q: TNodeId, name: &str, pt: TypeId) -> Option<bool> {
        let prefix = self.tpd.tpe(q);
        let [m] = self.type_members(prefix, name)[..] else { return None };
        let tpe = self.ref_type(Some(prefix), m);
        let info = self.method_info(tpe).unwrap_or(tpe);
        let instance = self.poly_instance(info, m, false);
        let clause = self.strip_implicit(instance);
        let result = self.u.method(clause).map(|c| c.result)?;
        self.u.method(result).is_none().then(|| self.conforms(result, pt))
    }
}
