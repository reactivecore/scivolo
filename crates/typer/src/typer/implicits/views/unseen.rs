// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Views that fit only by what the search knows and the place they are defined in does not, which
//! are not eligible (`fits_by_unseen_relations`).

use super::super::super::{Refusal, Typer};
use super::super::as_good::may_conform;
use super::super::candidates::Candidate;
use super::super::misfits::OTHER_TYPE;
use super::super::unseen::eligible_instance;
use super::fallback::receiver_type;
use super::view_kinds::{VIEW_CLASSES, extension_members};
use super::{Goal, ViewSearch};
use crate::tpd::TNodeId;
use tasty::{Binding, TypeId};

impl ViewSearch<'_> {
    /// Tells whether conversion `c` takes the tree to the goal, type variables taken as wildcards,
    /// only by what the search knows and the scope of `c` does not. A type parameter of `c` fits
    /// any type, but the parameter of a method, as of `implicit def view[T <: Int](s: Sh[T]): R`,
    /// one within its bounds only (dotty's `methodCandidateKind`, which approximates it, and
    /// `ViewProto.isMatchedBy`).
    pub fn is_unseen_view(&self, t: &mut Typer<'_>, c: Candidate) -> bool {
        let takes_bounded = |t: &mut Typer<'_>| {
            t.unconstrained(|t| {
                let info = declared_type(t, c);
                let info = t.poly_instance(info, c.sym, false);
                match view_parts(t, c, info) {
                    Some(view) if view.method => {
                        let param = t.types().wild_approx(view.param);
                        self.takes_tree(t, param)
                    }
                    _ => false,
                }
            })
        };
        let converts = |t: &mut Typer<'_>| {
            t.unconstrained(|t| {
                let info = declared_type(t, c);
                let info = eligible_instance(t, info, c.sym);
                let Some(view) = view_parts(t, c, info) else { return false };
                self.gives_goal(t, view.result) && self.takes_tree(t, view.param)
            })
        };
        t.fits_by_unseen_relations(c, takes_bounded) || t.fits_by_unseen_relations(c, converts)
    }

    /// Gives the container of extension method `name` that candidate `c` is for the tree as
    /// receiver (`fitting_container`), unless `check_seen` refuses it: a refusal of `c` that is no
    /// misfit counts only for one it does not.
    pub fn try_extension(&self, t: &mut Typer<'_>, c: Candidate, name: &str) -> Result<TNodeId, Refusal> {
        let found = self.fitting_container(t, c, name);
        if matches!(found, Err(r) if !r.is_misfit()) {
            self.check_seen(t, c, name)?;
        }
        found
    }

    /// Refuses candidate `c` if an extension method `name` of it takes the tree as its receiver only
    /// by what the search knows and the scope of `c` does not. Costs more than comparing the receiver,
    /// so `fitting_container` asks it once that fits, before it searches an implicit argument or
    /// expands a call, which may complete definitions and run macros.
    pub fn check_seen(&self, t: &mut Typer<'_>, c: Candidate, name: &str) -> Result<(), Refusal> {
        let takes = |t: &mut Typer<'_>| t.unconstrained(|t| self.takes_receiver(t, c, name));
        match t.fits_by_unseen_relations(c, takes) {
            true => Err(OTHER_TYPE),
            false => Ok(()),
        }
    }

    /// Tells whether an extension method `name` of the value of candidate `c` takes the tree as
    /// its receiver, implicit arguments not searched (dotty's `hasExtensionMethodNamed`).
    fn takes_receiver(&self, t: &mut Typer<'_>, c: Candidate, name: &str) -> bool {
        let info = declared_type(t, c);
        let info = eligible_instance(t, info, c.sym);
        let value = t.strip_implicit_clauses(info, c.sym).0;
        extension_members(t, value, name).unwrap_or_default().into_iter().any(|m| {
            let method = t.ref_type(Some(value), m);
            let info = t.method_info(method).unwrap_or(method);
            let info = eligible_instance(t, info, m);
            receiver_type(t, m, info).is_some_and(|receiver| self.takes_tree(t, receiver))
        })
    }

    /// Tells whether the tree fits parameter type `param`.
    fn takes_tree(&self, t: &mut Typer<'_>, param: TypeId) -> bool {
        let arg = t.tpd.tpe(self.tree);
        let arg = t.types().wild_approx(arg);
        may_conform(&mut t.types(), arg, param)
    }

    /// Tells whether the result type `result` of a view fits the goal if that is a type.
    fn gives_goal(&self, t: &mut Typer<'_>, result: TypeId) -> bool {
        let Goal::Conform(pt) = self.goal else { return true };
        let pt = t.types().wild_approx(pt);
        t.u.method(result).is_some() || may_conform(&mut t.types(), result, pt)
    }
}

/// What a conversion takes and gives.
struct ViewParts {
    param: TypeId,
    result: TypeId,
    /// Whether it is a method, not a value of class `Conversion` or `<:<`.
    method: bool,
}

/// Determines the type of candidate `c` seen from its prefix, a by-name one's result.
fn declared_type(t: &mut Typer<'_>, c: Candidate) -> TypeId {
    t.complete(c.sym);
    let tpe = t.ref_type(c.prefix, c.sym);
    let info = t.method_info(tpe).unwrap_or(tpe);
    t.u.by_name(info).unwrap_or(info)
}

/// Determines what conversion `c` of the instantiated type `info` takes and gives, its implicit
/// clauses left out: the one parameter and the result of a method, the type arguments of a
/// `Conversion` or `<:<`.
fn view_parts(t: &mut Typer<'_>, c: Candidate, info: TypeId) -> Option<ViewParts> {
    let value = t.strip_implicit_clauses(info, c.sym).0;
    if let Some(Binding { params, result, .. }) = t.u.method(value) {
        let [(_, param)] = params[..] else { return None };
        let result = t.strip_implicit_clauses(result, c.sym).0;
        return Some(ViewParts { param: t.u.by_name(param).unwrap_or(param), result, method: true });
    }
    let value = t.u.widen(value);
    VIEW_CLASSES.iter().find_map(|name| {
        let class = t.resolve_full_name(name, true)?;
        let base = t.u.base_type(value, class)?;
        match *t.u.applied(base)?.1 {
            [param, result] => Some(ViewParts { param, result, method: false }),
            _ => None,
        }
    })
}
