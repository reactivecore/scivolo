// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! A view on the qualifier of an application whose method does not apply to the arguments
//! (dotty's `tryWithImplicitOnQualifier`, `tryInsertImplicitOnQualifier`).

use super::super::super::overloads::ArgMatch;
use super::super::super::{Pt, Typer};
use super::super::divergence::THROUGH_CONVERSION;
use super::member_fits::{constrain_by_member, member_applies};
use super::plain_args::is_retypable_arg;
use super::{Goal, ViewSearch, Viewed};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree};
use names::nme;
use syntax::ast::Span;
use syntax::config::Features;
use tasty::{SymbolId, Type, TypeId};

/// How a selection whose members do not apply to the arguments is retried.
pub enum QualifierView {
    /// As a call of the extension methods in scope.
    Extension,
    /// As a call of an extension method of this implicit value or companion object.
    Implicit(super::super::candidates::Candidate),
    /// On the qualifier converted.
    Converted(TNodeId),
}

impl Typer<'_> {
    /// Decides how selection `qual.name` is retried when none of `syms`, its members as seen
    /// from `prefix`, applies to the literal or path arguments of `pt`, as `1.max("a")`: as an
    /// extension call if one in scope takes `qual`, else on `qual` converted to have a member
    /// `name` that takes the arguments, or, if the only one of `syms` takes them as a tuple, that
    /// takes their tuple, as `Box(1).pair(3, 4)` for `def pair(x: Int)` beside a view's
    /// `def pair(x: Int, y: Int)`; `None` otherwise.
    pub fn qualifier_view(
        &mut self,
        qual: TNodeId,
        (prefix, syms): (TypeId, &[SymbolId]),
        name: &str,
        pt: Pt,
        ctx: Ctx,
    ) -> Option<QualifierView> {
        let Pt::Fun(proto) = pt else { return None };
        let args = self.viewed_args((prefix, syms), name, proto, ctx)?;
        let arg_ctx = self.protos[proto].ctx;
        let kept = self.kept_typed_args(proto, &args);
        let kept_at = |i: usize| kept.as_ref().and_then(|k| k[i]);
        if !self.args_retypable(proto, kept.is_some())
            || !args.iter().enumerate().all(|(i, &a)| kept_at(i).is_some() || is_retypable_arg(self.ast, a))
        {
            return None;
        }
        let names = self.name_mark();
        let tried = self.forgetting_definitions(&args, |t| {
            t.explored(|t| {
                let (mut types, mut typed_args) = (Vec::new(), Vec::new());
                for (i, &a) in args.iter().enumerate() {
                    let typed = kept_at(i).unwrap_or_else(|| t.unexpected_arg(a, arg_ctx));
                    let tpe = t.zonk(t.tpd.tpe(typed));
                    let tpe = kept_at(i).and_then(|_| t.empty_method_result(tpe)).unwrap_or(tpe);
                    let info = t.method_info(tpe).unwrap_or(tpe);
                    if matches!(t.u.ty(info), Type::Method { .. } | Type::Poly { .. }) {
                        return (true, types);
                    }
                    types.push(tpe);
                    typed_args.push(typed);
                }
                let adapted = match syms {
                    [s] => constants_adapted(t, *s, prefix, &typed_args, &types),
                    _ => types.clone(),
                };
                let applies = |t: &mut Typer<'_>, s, views| {
                    t.applicable(s, Some(prefix), &adapted, views, ArgMatch::CompatibleCap, arg_ctx)
                };
                let direct = syms.iter().any(|&s| applies(t, s, false) == Some(true));
                let fits = direct
                    || syms.iter().any(|&s| {
                        applies(t, s, true).unwrap_or_else(|| {
                            !value_without_apply(t, s, prefix)
                                || syms.len() == 1 && value_viewed_apply(t, s, prefix, ctx)
                        })
                    });
                (fits, types)
            })
        });
        let (fits, types) = tried.result;
        if fits {
            self.restore_names(names);
        }
        if fits || !tried.diags.is_empty() {
            return None;
        }
        if self.extension_visible(name, ctx) && !self.extensions_reject(qual, name, Pt::Any, ctx) {
            return Some(QualifierView::Extension);
        }
        let all_args = args == self.protos[proto].args;
        let dual = tupled_dual(self, syms, types.clone(), ctx);
        let tupled = dual.len() != types.len();
        if tupled && let Some(q) = self.converted_for(qual, name, (proto, all_args), (&types, false), ctx) {
            return Some(q);
        }
        let converted = self.converted_for(qual, name, (proto, all_args), (&dual, tupled), ctx);
        converted.or_else(|| kept.and_then(|_| self.converted_retyped(qual, name, (proto, &args), ctx)))
    }

    /// Finds `qual` converted to have a member `name` that applies to arguments of `types`, those
    /// of `proto` if `all_args`, else of some of them, as one tuple if `tupled`, or an implicit
    /// value with an extension method `name` for `qual`, whatever its arguments; a member that
    /// takes them untupled constrains their types (dotty's `tryExtensionOrConversion`).
    pub fn converted_for(
        &mut self,
        qual: TNodeId,
        name: &str,
        (proto, all_args): (usize, bool),
        (types, tupled): (&[TypeId], bool),
        ctx: Ctx,
    ) -> Option<QualifierView> {
        let types = types.to_vec();
        let view_proto = self.applied_view_proto(proto, types.clone(), all_args);
        let goal = Goal::Applied(name, &view_proto);
        let tried = self.explored(|t| match t.viewed(qual, goal, ctx) {
            Ok(Some(Viewed::Converted(q))) => Ok(Some(member_applies(t, q, name, &types, ctx))),
            Ok(Some(Viewed::Extension(_))) => Ok(Some(true)),
            Ok(None) => Ok(Some(false)),
            Err(what) if what == THROUGH_CONVERSION => Err(what),
            _ => Ok(None),
        });
        let converted = match tried.result {
            Err(what) => {
                self.unsupported_at(self.tpd.span(qual), what);
                None
            }
            _ if !tried.clean => None,
            Ok(Some(true)) => match self.viewed(qual, goal, ctx) {
                Ok(Some(Viewed::Converted(q))) => Some(q),
                Ok(Some(Viewed::Extension(c))) => return Some(QualifierView::Implicit(c)),
                _ => None,
            },
            Ok(Some(false)) => ViewSearch::new(qual, goal, ctx).arg_scope_view(self, name, &types),
            Ok(None) => None,
        };
        if let Some(q) = converted
            && !tupled
        {
            constrain_by_member(self, q, name, &types, ctx);
        }
        converted.map(QualifierView::Converted)
    }
}

/// Whether member `s` of `prefix` is a value or a method without parameters whose type has no
/// `apply`, which no arguments apply to, as `def end: Int` beside `def end(i: Int)` for
/// `m.end(g)` (dotty's `isApplicableType` of a value).
fn value_without_apply(t: &mut Typer<'_>, s: SymbolId, prefix: TypeId) -> bool {
    if !t.is_nullary(s) && t.u.symbol(s).kind != tasty::Kind::Val {
        return false;
    }
    let result = value_type(t, s, prefix);
    t.u.class_symbol(result).is_some() && t.non_private_members(result, nme::APPLY).is_empty()
}

/// Whether a view gives the value of member `s` of `prefix` an `apply`, as a `String` has one: the
/// arguments are then those of that `apply` (dotty's `tryInsertApplyOrImplicit`).
fn value_viewed_apply(t: &mut Typer<'_>, s: SymbolId, prefix: TypeId, ctx: Ctx) -> bool {
    let result = value_type(t, s, prefix);
    let value = t.tpd.node(Tree::TypeTree { inferred: true }, Span::NONE, Some(result), None);
    !matches!(t.viewed(value, Goal::Member(nme::APPLY), ctx), Ok(None))
}

/// Determines the type of the value of `s`, a value or a method without parameters of `prefix`.
fn value_type(t: &mut Typer<'_>, s: SymbolId, prefix: TypeId) -> TypeId {
    let info = t.u.member_info(prefix, s);
    t.u.by_name(info).unwrap_or_else(|| t.u.result_type(info))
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

/// Gives `types`, those of constant arguments `args` that convert to their parameter of `alt`
/// as that parameter's type (dotty's `adaptConstant` of an argument of a single alternative).
fn constants_adapted(
    t: &mut Typer<'_>,
    alt: SymbolId,
    prefix: TypeId,
    args: &[TNodeId],
    types: &[TypeId],
) -> Vec<TypeId> {
    let params = t.param_types(alt, Some(prefix), true).map_or_else(Vec::new, |(p, _)| p);
    let mut adapted = types.to_vec();
    for ((&a, &p), ty) in args.iter().zip(&params).zip(&mut adapted) {
        if let Some(c) = t.constant_of(a)
            && t.convert_constant(&c, p).is_some()
        {
            *ty = p;
        }
    }
    adapted
}
