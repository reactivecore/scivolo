// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! A view on the qualifier of an application whose method does not apply to the arguments
//! (dotty's `tryWithImplicitOnQualifier`, `tryInsertImplicitOnQualifier`).

use super::super::super::late_views::Retried;
use super::super::super::overloads::{ArgTypes, unknown_param_function};
use super::super::super::{Pt, Typer, state::TyperMark};
use super::super::divergence::THROUGH_CONVERSION;
use super::member_fits::constrain_by_member;
use super::{Goal, Viewed};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::NodeId;
use syntax::config::Features;
use tasty::{SymbolId, TypeId};

/// How a selection whose members do not apply to the arguments is retried.
pub enum QualifierView {
    /// As a call of the extension methods in scope.
    Extension,
    /// As a call of an extension method of this implicit value or companion object.
    Implicit(TNodeId),
    /// On the qualifier converted.
    Converted(TNodeId),
}

impl Typer<'_> {
    /// Decides how `retried`, a selection called with the arguments of `proto` that failed, is
    /// typed again: as an extension call if an extension method in scope takes its qualifier, else
    /// on the qualifier converted to have a member of its name that takes the arguments, as
    /// `1.max(big)` with `big: BigInt`, or, if its only member takes them as a tuple, that takes
    /// their tuple, as `Box(1).pair(3, 4)` for `def pair(x: Int)` beside a view's `def pair(x: Int,
    /// y: Int)`, unless the call failed for an error inside that tuple. `None` if a member may take
    /// the arguments, also converted ones, if one has an error of its own, or if there is no view.
    /// A reference to several alternatives fits no member, so only an extension method may take one
    /// (dotty's `TestApplication.argOK`).
    ///
    /// The arguments the call did not keep typed are typed without an expected type and stay typed
    /// for the call that follows, but functions with parameters of unknown types; if those kept
    /// find no view, all are typed again that way (docs/upstream-bugs.md, 40).
    pub fn qualifier_view(&mut self, retried: Retried, proto: usize) -> Option<QualifierView> {
        let Retried { qual, prefix, syms, structural, name, ctx, .. } = retried;
        if syms.len() > 1 {
            self.settle_overloaded_args(proto);
        }
        self.late_views.alone.clear();
        let tuple_errs = std::mem::take(&mut self.late_views.tuple_errs);
        if self.functions_err_inside((prefix, &syms), proto, ctx) || !self.args_retypable(proto) {
            return None;
        }
        let (args, untupled) = match self.untupled_args(proto, &syms) {
            Some(elems) => (elems, true),
            None => (self.protos[proto].args.clone(), false),
        };
        let kept = self.protos[proto].typed.is_some();
        let types = match untupled {
            true => self.explored_types(&args, proto)?,
            false => match self.typed_alone(proto) {
                Ok(types) => {
                    self.late_views.alone.clear();
                    types
                }
                Err(errors) => {
                    self.late_views.alone = errors;
                    return None;
                }
            },
        };
        let overloaded = args.iter().any(|&a| self.is_kept_overloaded(proto, a));
        if !overloaded
            && self.members_take((&syms, prefix), ArgTypes { proto, types: &types, all: !untupled }, ctx)
        {
            return None;
        }
        if structural.is_some_and(|method| self.structural_takes(method, proto, &types, ctx)) {
            return None;
        }
        if self.extension_visible(&name, ctx) && !self.extensions_reject(qual, &name, Pt::Any, ctx) {
            return Some(QualifierView::Extension);
        }
        if overloaded {
            let view = self.converted_for(qual, &name, (proto, !untupled), (&types, false), ctx);
            return view.filter(|v| matches!(v, QualifierView::Implicit(_)));
        }

        let dual = tupled_dual(self, &syms, types.clone(), ctx);
        let tupled = dual.len() != types.len();
        if tupled && let Some(q) = self.converted_for(qual, &name, (proto, !untupled), (&types, false), ctx) {
            return Some(q);
        }
        if !(tupled && tuple_errs)
            && let Some(q) = self.converted_for(qual, &name, (proto, !untupled), (&dual, tupled), ctx)
        {
            return Some(q);
        }
        if !kept || args.iter().any(|&a| unknown_param_function(self, a).is_some()) {
            return None;
        }
        self.drop_typed_args(proto);
        let types = self.typed_alone(proto).ok()?;
        self.converted_for(qual, &name, (proto, true), (&types, false), ctx)
    }

    /// Gives the types of `args`, the elements of the tuple argument of `proto`, typed speculatively
    /// without expected types; `None` if that reports an error or a refusal.
    fn explored_types(&mut self, args: &[NodeId], proto: usize) -> Option<Vec<TypeId>> {
        let ctx = self.protos[proto].ctx;
        let names = self.name_mark();
        let tried = self.forgetting_definitions(args, |t| {
            t.explored(|t| {
                let types = args.iter().map(|&a| t.type_alone((proto, a), ctx).map(|(_, tpe)| tpe));
                types.collect::<Option<Vec<TypeId>>>()
            })
        });
        self.restore_names(names);
        tried.result.filter(|_| tried.diags.is_empty() && tried.clean)
    }

    /// Finds `qual` converted to have a member `name` that applies to arguments of `types`, those
    /// of `proto` if `all_args`, else of some of them, as one tuple if `tupled`, or an implicit
    /// value with an extension method `name` for `qual`, whatever its arguments; a member that
    /// takes them untupled constrains their types (dotty's `tryExtensionOrConversion`). The type
    /// variables of `qual` are instantiated first, `St[?A]` of `St(1).m("a")` to `St[Int]`.
    fn converted_for(
        &mut self,
        qual: TNodeId,
        name: &str,
        (proto, all_args): (usize, bool),
        (types, tupled): (&[TypeId], bool),
        ctx: Ctx,
    ) -> Option<QualifierView> {
        self.defined_fail_bottom(self.tpd.tpe(qual));
        let view_proto = self.applied_view_proto(proto, types.to_vec(), all_args);
        let goal = Goal::Applied(name, &view_proto);
        let before = TyperMark::trial(self);
        let found = self.viewed(qual, goal, ctx);
        match found {
            Ok(Some(view)) if !before.reports.recorded(self) => {
                before.commit();
                Some(match view {
                    Viewed::Extension(container) => QualifierView::Implicit(container),
                    Viewed::Converted(q) => {
                        if !tupled {
                            constrain_by_member(self, q, name, &view_proto, ctx);
                        }
                        QualifierView::Converted(q)
                    }
                })
            }
            _ => {
                before.abandon(self);
                if found.is_err_and(|what| what == THROUGH_CONVERSION) {
                    self.unsupported_at(self.tpd.span(qual), THROUGH_CONVERSION);
                }
                None
            }
        }
    }
}

/// Gives argument types `types` as the one type of their tuple if the only one of `syms` takes
/// one parameter and auto-tupling is enabled (dotty's `FunProto.tupledDual`).
fn tupled_dual(t: &mut Typer<'_>, syms: &[SymbolId], types: Vec<TypeId>, ctx: Ctx) -> Vec<TypeId> {
    let (&[s], n) = (syms, types.len()) else { return types };
    if n < 2 || !t.is_unary(s) || t.feature_enabled(Features::NO_AUTO_TUPLING, nme::NO_AUTO_TUPLING, ctx) {
        return types;
    }
    match t.resolve_full_name(&format!("scala.Tuple{n}"), true) {
        Some(class) => vec![crate::defn::applied(t.u, class, types)],
        None => types,
    }
}
