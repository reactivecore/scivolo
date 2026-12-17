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
    /// or polymorphic type inside the type, or to the `this` of a recursive type, are not checked.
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

        let span = self.tpd.span(tpt);
        let shown = self.u.show_user(tpe);
        parts.retain(|&p| {
            !has_lambda_param(self.u, p)
                && !self.u.any_part(p, &mut |u, x| matches!(u.ty(x), Type::RecThis(_)))
        });
        for part in parts {
            let Some((tycon, args)) = self.u.applied(part).map(|(c, a)| (c, a.to_vec())) else { continue };
            let suffix = match part == tpe {
                true => format!(" in inferred type {shown}"),
                false => format!(" in subpart {} of inferred type {shown}", self.u.show_user(part)),
            };
            let arg_spans = vec![span.focus(); args.len()];
            let app = Application { tpe: part, tycon, args: &args, arg_spans: &arg_spans, span };
            self.check_application(&app, untyped, &suffix);
        }
    }
}

/// Tells whether `t` refers to a parameter of a type lambda or polymorphic type.
pub fn has_lambda_param(u: &Universe, t: TypeId) -> bool {
    u.any_part(t, &mut |u, part| matches!(u.ty(part), Type::Param(..) | Type::Local(..)))
}

/// Tells whether `t` is a type tree the typer inferred where the source gives none: of zero
/// extent, unlike the type arguments inferred for a call, which span the function.
pub fn is_inferred(tpd: &Tpd, t: TNodeId) -> bool {
    let span = tpd.span(t);
    matches!(tpd.tree(t), T::TypeTree { inferred: true }) && span.exists() && span.start() == span.end()
}
