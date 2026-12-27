// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Views that fit only by what the search knows and the place they are defined in does not, which
//! are not eligible (`fits_by_unseen_relations`).

use super::super::super::{Refusal, Typer};
use super::super::as_good::relaxed_conforms;
use super::super::candidates::Candidate;
use super::super::misfits::OTHER_TYPE;
use super::fallback::receiver_type;
use super::view_kinds::{VIEW_CLASSES, extension_members};
use super::{Goal, ViewSearch};
use crate::tpd::TNodeId;
use tasty::{Binding, TypeId};

impl ViewSearch<'_> {
    /// Tells whether conversion `c`, its type parameters and the type variables taken as
    /// wildcards, takes the tree to the goal only by what the search knows and the scope of `c`
    /// does not.
    pub fn is_unseen_view(&self, t: &mut Typer<'_>, c: Candidate) -> bool {
        let arg = t.tpd.tpe(self.tree);
        t.fits_by_unseen_relations(c, |t| {
            t.unconstrained(|t| {
                let Some((param, result)) = view_parts(t, c) else { return false };
                let mut ops = t.types();
                let (arg, param) = (ops.wild_approx(arg), ops.wild_approx(param));
                let to_goal = match self.goal {
                    Goal::Conform(pt) => {
                        let (result, pt) = (ops.wild_approx(result), ops.wild_approx(pt));
                        ops.u.method(result).is_some() || relaxed_conforms(&mut ops, result, pt)
                    }
                    _ => true,
                };
                to_goal && relaxed_conforms(&mut ops, arg, param)
            })
        })
    }

    /// Gives the container of extension method `name` that candidate `c` is for the tree as
    /// receiver (`fitting_container`), unless it takes the receiver only by what the search knows
    /// and the scope of `c` does not.
    pub fn try_extension(&self, t: &mut Typer<'_>, c: Candidate, name: &str) -> Result<TNodeId, Refusal> {
        let takes = |t: &mut Typer<'_>| t.unconstrained(|t| self.takes_receiver(t, c, name));
        match t.fits_by_unseen_relations(c, takes) {
            true => Err(OTHER_TYPE),
            false => self.fitting_container(t, c, name),
        }
    }

    /// Tells whether an extension method `name` of the value of candidate `c` takes the tree as
    /// its receiver, type parameters and type variables taken as wildcards and implicit arguments
    /// not searched (dotty's `hasExtensionMethodNamed`).
    fn takes_receiver(&self, t: &mut Typer<'_>, c: Candidate, name: &str) -> bool {
        let value = declared_value(t, c);
        let from = t.tpd.tpe(self.tree);
        extension_members(t, value, name).unwrap_or_default().into_iter().any(|m| {
            let method = t.ref_type(Some(value), m);
            let info = t.method_info(method).unwrap_or(method);
            let Some(receiver) = receiver_type(t, m, info) else { return false };
            let mut ops = t.types();
            let (from, receiver) = (ops.wild_approx(from), ops.wild_approx(receiver));
            relaxed_conforms(&mut ops, from, receiver)
        })
    }
}

/// Determines the type of candidate `c` applied to fresh type variables and without its implicit
/// clauses.
fn declared_value(t: &mut Typer<'_>, c: Candidate) -> TypeId {
    t.complete(c.sym);
    let tpe = t.ref_type(c.prefix, c.sym);
    let info = t.method_info(tpe).unwrap_or(tpe);
    let info = t.u.by_name(info).unwrap_or(info);
    let tpe = t.poly_instance(info, c.sym, false);
    t.strip_implicit_clauses(tpe, c.sym).0
}

/// Determines what conversion `c` takes and gives, its implicit clauses left out: the one
/// parameter and the result of a method, the type arguments of a `Conversion` or `<:<`.
fn view_parts(t: &mut Typer<'_>, c: Candidate) -> Option<(TypeId, TypeId)> {
    let value = declared_value(t, c);
    if let Some(Binding { params, result, .. }) = t.u.method(value) {
        let [(_, param)] = params[..] else { return None };
        let result = t.strip_implicit_clauses(result, c.sym).0;
        return Some((t.u.by_name(param).unwrap_or(param), result));
    }
    let value = t.u.widen(value);
    VIEW_CLASSES.iter().find_map(|name| {
        let class = t.resolve_full_name(name, true)?;
        let base = t.u.base_type(value, class)?;
        match *t.u.applied(base)?.1 {
            [from, to] => Some((from, to)),
            _ => None,
        }
    })
}
