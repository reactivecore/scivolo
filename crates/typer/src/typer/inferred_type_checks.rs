// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//! The checks of the applied types inside inferred types (dotty's `checkAppliedTypesIn`).

use super::Typer;
use super::application_checks::Application;
use crate::tpd::{TNodeId, Tpd, Tree as T};
use tasty::{Type, TypeId, Universe};

impl Typer<'_> {
    /// Reports each applied type inside the type of inferred type tree `tpt` with an argument
    /// outside its bounds or applying an abstract higher-kinded type to a wildcard, as
    /// `Contra[Nothing]` for `class Contra[-T >: Null]`, each error at `tpt` and naming the inferred
    /// type; nothing once an error was reported. Inside a case this typer did not type if `untyped`
    /// (dotty's `checkInferredWellFormed`). Applications referring to a parameter of a type lambda
    /// or polymorphic type inside the type, or to the `this` of a recursive type other than as an
    /// argument (`Node[this]` of `{z => Node[z]}` is checked), are not checked.
    pub fn check_inferred_type(&mut self, tpt: TNodeId, untyped: bool) {
        if self.diags.has_errors() {
            return;
        }
        let tpe = self.tpd.tpe(tpt);
        let mut parts: Vec<TypeId> = Vec::new();
        self.u.for_each_part(tpe, &mut |u, part| {
            if u.applied(part).is_some() {
                parts.push(part);
            }
        });

        let mut recs: Vec<TypeId> = Vec::new();
        self.u.for_each_part(tpe, &mut |u, part| {
            if matches!(u.ty(part), Type::Rec(..)) {
                recs.push(part);
            }
        });

        let span = self.tpd.span(tpt);
        parts.retain(|&p| !has_lambda_param(self.u, p) && !has_nested_rec_this(self.u, p, &recs));
        for part in parts {
            let Some((tycon, args)) = self.u.applied(part).map(|(c, a)| (c, a.to_vec())) else { continue };
            let arg_spans = vec![span.focus(); args.len()];
            let app = Application { tpe: part, tycon, args: &args, arg_spans: &arg_spans, span, recs: &recs };
            self.check_application(&app, untyped, Some(tpe));
        }
    }

    /// Builds the end of an error about type `part` of the inferred type `inferred`, as
    /// ` in subpart Box[Int] of inferred type List[Box[Int]]`; empty without one.
    pub fn place_in_inferred(&mut self, part: TypeId, inferred: Option<TypeId>) -> String {
        let Some(tpe) = inferred else { return String::new() };
        let shown = self.u.show_user(tpe);
        match part == tpe {
            true => format!(" in inferred type {shown}"),
            false => format!(" in subpart {} of inferred type {shown}", self.u.show_user(part)),
        }
    }
}

/// Tells whether `t` refers to a parameter of a type lambda or polymorphic type.
pub fn has_lambda_param(u: &Universe, t: TypeId) -> bool {
    u.any_part(t, &mut |u, part| matches!(u.ty(part), Type::Param(..) | Type::Local(..)))
}

/// Finds among `recs` the recursive type whose `this` is `t`.
pub fn rec_of_this(u: &Universe, recs: &[TypeId], t: TypeId) -> Option<TypeId> {
    let Type::RecThis(b) = *u.ty(t) else { return None };
    recs.iter().copied().find(|&r| matches!(*u.ty(r), Type::Rec(x, _) if x == b))
}

/// Tells whether applied type `t` refers to the `this` of a recursive type other than as an
/// argument that is the `this` of one of `recs`.
fn has_nested_rec_this(u: &mut Universe, t: TypeId, recs: &[TypeId]) -> bool {
    let Some((tycon, args)) = u.applied(t).map(|(c, a)| (c, a.to_vec())) else { return false };
    let refers = |u: &mut Universe, x| u.any_part(x, &mut |u, p| matches!(u.ty(p), Type::RecThis(_)));
    refers(u, tycon) || args.into_iter().any(|a| rec_of_this(u, recs, a).is_none() && refers(u, a))
}

/// Tells whether `t` is a type tree the typer inferred where the source gives none: of zero
/// extent, unlike the type arguments inferred for a call, which span the function.
pub fn is_inferred(tpd: &Tpd, t: TNodeId) -> bool {
    let span = tpd.span(t);
    matches!(tpd.tree(t), T::TypeTree { inferred: true }) && span.exists() && span.start() == span.end()
}
