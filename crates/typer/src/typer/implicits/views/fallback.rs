// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The in-scope extension methods a selection cannot call, so that the implicit scope is searched
//! as dotty's `tryExtensionOrConversion` does when the in-scope extension method fails.

use super::super::super::extension_calls::extension_ctx;
use super::super::super::idents::Found;
use super::super::super::overloads::NO_APPLICABLE;
use super::super::super::{Pt, Typer};
use super::{Goal, Viewed};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::{NodeId, TName, Tree};
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Tells whether no extension method named `name` that `ctx` sees takes `qual` as its
    /// receiver, as `extension (s: String) def twice` for `1.twice`: its type, also with its
    /// wildcards captured, conforms to none of their receiver types, their type parameters as
    /// variables constrained first by the result conforming to `pt`, and no implicit view converts
    /// it to one, or a `using` clause right after the receiver finds no argument, unless `pt`
    /// passes it explicitly (`s.value(using st)`). Under `pt` `Shown`, `extension [T](s: Setting[T]) def value: T` rejects
    /// `Setting[Int]`, as dotty's `extMethodApply` fails for `value[Shown](settings.max)`.
    pub fn extensions_reject(&mut self, qual: TNodeId, name: &str, pt: Pt, ctx: Ctx) -> bool {
        let Ok(Some(found)) = self.find_ref(name, false, extension_ctx(ctx)) else { return false };
        self.receivers_reject(qual, found, pt, ctx)
    }

    /// Tells whether none of the extension methods `found` takes `qual` as its receiver under
    /// `pt`, as `extensions_reject` decides.
    pub fn receivers_reject(&mut self, qual: TNodeId, found: Found, pt: Pt, ctx: Ctx) -> bool {
        if self.is_error_found(&found) {
            return false;
        }
        let qual_tpe = self.zonk(self.tpd.tpe(qual));
        let qual_tpe = self.u.widen(qual_tpe);
        let using_given = matches!(pt, Pt::Fun(p) if self.protos[p].using);
        for s in found.syms {
            if !self.u.symbol(s).is_extension() {
                return false;
            }
            self.complete(s);
            let info = self.u.info(s);
            let info = match (found.prefix, self.u.symbol(s).owner) {
                (Some(p), Some(owner)) => self.u.as_seen_from(info, p, owner),
                _ => info,
            };
            let (accepted, clean, _) = self.speculatively(|t| {
                let Some(clause) = receiver_clause(t, s, info) else { return true };
                if let Some(rest) = clause.rest {
                    let _ = t.constrain_applied_result(Some(s), rest, pt);
                }
                let receiver = clause.receiver;
                let fits = t.conforms(qual_tpe, receiver)
                    || t.captured_wildcards(qual_tpe).is_some_and(|c| t.conforms(c, receiver))
                    || !matches!(t.viewed(qual, Goal::Conform(receiver), ctx), Ok(None));
                fits && (using_given
                    || !clause.rest.is_some_and(|rest| using_args_missing(t, rest, qual, ctx)))
            });
            if accepted || !clean {
                return false;
            }
        }
        true
    }

    /// Types selection `id` of `name` from `qual` through a given extension method or an implicit
    /// conversion of `qual`, as `s.hidden` for a private `hidden` of `s` and a conversion of `s`
    /// to a class with a public one; `Ok(None)` if the view search finds neither.
    pub fn view_select(
        &mut self,
        id: NodeId,
        qual: TNodeId,
        name: TName,
        pt: Pt,
        ctx: Ctx,
    ) -> Result<Option<TNodeId>, &'static str> {
        let text = self.text(name.name).to_owned();
        if text == nme::CONSTRUCTOR {
            return Ok(None);
        }
        Ok(match self.viewed(qual, Goal::of_select(&text, pt), ctx)? {
            Some(Viewed::Extension(c)) => Some(self.implicit_extension_select(id, qual, c, name, pt, ctx)),
            Some(Viewed::Converted(q)) => {
                let qualifier = self.spliced(q);
                let select = self.ast.node(Tree::Select { qualifier, name });
                self.ast.with_span(select, self.ast.span(id));
                Some(self.typed_select(select, qualifier, name, pt, ctx))
            }
            _ => None,
        })
    }

    /// Types selection `id` of `name` from `qual` as a call of the extension methods named `name`
    /// that `ctx` sees; where none applies to the arguments of `pt`, through a given extension
    /// method or an implicit conversion of `qual` instead, else with the extensions' failure
    /// (dotty's `tryExtensionOrConversion`), as `"a" should "b"` for the overloaded
    /// `extension [T](t: T) def should(m: Matcher[T])` and a conversion of `String` to a class
    /// with `should(right: String)`.
    pub fn extension_or_view_select(
        &mut self,
        id: NodeId,
        qual: TNodeId,
        name: TName,
        pt: Pt,
        ctx: Ctx,
    ) -> TNodeId {
        let before = self.unsupported.clone();
        let (attempt, dictionary, diags) =
            (self.constraint.attempt(), self.history.snapshot(), self.diags.items.len());
        let call = self.extension_select(id, qual, name, pt, ctx);
        let unapplicable = self.unsupported.as_ref().is_some_and(|(_, what)| what == NO_APPLICABLE);
        if self.unsupported == before || !unapplicable || !matches!(pt, Pt::Fun(_)) {
            return call;
        }

        let failure = std::mem::replace(&mut self.unsupported, before.clone());
        self.constraint.abandon(attempt);
        self.history.restore(dictionary);
        let failed_diags = self.diags.items.split_off(diags);
        match self.view_select(id, qual, name, pt, ctx) {
            Ok(Some(viewed)) if self.unsupported == before => viewed,
            _ => {
                self.unsupported = failure;
                self.diags.items.extend(failed_diags);
                call
            }
        }
    }

    /// Tells whether a view search finds an extension or a conversion for the selection of `name`
    /// from `qual`, tried without changing the constraint.
    pub fn implicit_member_found(&mut self, qual: TNodeId, name: &str, ctx: Ctx) -> bool {
        let (found, clean, _) = self.speculatively(|t| t.viewed(qual, Goal::Member(name), ctx));
        clean && matches!(found, Ok(Some(Viewed::Extension(_) | Viewed::Converted(_))))
    }
}

/// Tells whether `rest`, the type after an extension method's receiver clause, starts with a
/// `using` clause one of whose arguments no implicit search finds, as `(using SettingsState)` of
/// `extension [T](s: Setting[T]) def value` where only a `Context` is given.
fn using_args_missing(t: &mut Typer<'_>, rest: TypeId, qual: TNodeId, ctx: Ctx) -> bool {
    let Type::Method { binder, params, implicit: true, .. } = *t.u.ty(rest) else { return false };
    let at = t.tpd.get(qual).span;
    let formals: Vec<TypeId> = t.u.params_of(params).iter().map(|&(_, p)| p).collect();
    formals
        .into_iter()
        .any(|p| !t.mentions_params(p, binder, None) && t.implicit_exists(p, at, ctx, 0) == Ok(false))
}

/// The receiver clause of an extension method's type.
pub struct ReceiverClause {
    /// The type of the receiver parameter.
    pub receiver: TypeId,
    /// The type after the receiver clause; `None` where it refers to the parameters of the
    /// clauses up to it.
    pub rest: Option<TypeId>,
}

/// The type of the first parameter after the leading implicit clauses of method type `info`,
/// the type parameters of `method` replaced by fresh type variables; `None` for a dependent or
/// by-name receiver.
pub fn receiver_type(t: &mut Typer<'_>, method: SymbolId, info: TypeId) -> Option<TypeId> {
    receiver_clause(t, method, info).map(|c| c.receiver)
}

/// The receiver clause of method type `info` as `receiver_type` finds it, with the type after it.
pub fn receiver_clause(t: &mut Typer<'_>, method: SymbolId, info: TypeId) -> Option<ReceiverClause> {
    let mut tpe = info;
    let tparams = t.u.type_params(method);
    let mut binders = Vec::new();
    let clause = loop {
        match *t.u.ty(tpe) {
            Type::Poly { binder, params, result } => {
                let names: Vec<tasty::NameId> = t.u.params_of(params).iter().map(|&(n, _)| n).collect();
                let vars: Vec<TypeId> = names.iter().map(|_| t.constraint.fresh(t.u)).collect();
                let inst = |t: &mut Typer<'_>, x: TypeId| {
                    let x = t.u.subst(x, binder, &names, &vars);
                    t.u.map_type(x, &mut |u, part| {
                        let s = u.sym_of(part)?;
                        tparams.iter().position(|&p| p == s).and_then(|i| vars.get(i).copied())
                    })
                };
                for (i, &v) in vars.iter().enumerate() {
                    let bounds = t.u.params_of(params)[i].1;
                    let bounds = inst(t, bounds);
                    if let (Some(lo), hi, 0) = t.bounds_of(bounds) {
                        t.constraint.declare(t.u, v, lo, hi);
                        let _ = t.conforms(lo, v) && t.conforms(v, hi);
                    }
                }
                tpe = inst(t, result);
            }
            Type::Method { binder, result, implicit: true, .. } => {
                binders.push(binder);
                tpe = result;
            }
            Type::Method { binder, params, result, .. } => {
                let first = t.u.params_of(params).first()?.1;
                binders.push(binder);
                let dependent = binders.iter().any(|&b| t.mentions_params(first, b, None));
                let rest = (!binders.iter().any(|&b| t.mentions_params(result, b, None))).then_some(result);
                break (!dependent).then_some(ReceiverClause { receiver: first, rest })?;
            }
            _ => return None,
        }
    };
    t.u.by_name(clause.receiver).is_none().then_some(clause)
}
