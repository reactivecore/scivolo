// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Selections `qual.name` (dotty's `typedSelect`).

use super::implicits::{Goal, QualifierView, Viewed};
use super::late_views::Chosen;
use super::overloads::{NO_APPLICABLE, NO_SIZE};
use super::source_splices::STAGING_REFERENCE;
use super::{Pt, Typer, not_a_member::MEMBER_NOT_FOUND};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, TName, Tree as S};
use syntax::names::Name;
use tasty::SymbolId;

/// The term member a qualifier is selected for.
pub struct SelectedMember {
    /// Its name and what is expected of it (dotty's `SelectionProto`).
    pub member: (Name, Pt),
    /// The selection.
    pub select: NodeId,
}

impl Typer<'_> {
    pub fn typed_select(&mut self, id: NodeId, qualifier: NodeId, name: TName, pt: Pt, ctx: Ctx) -> TNodeId {
        if let Some(t) = self.cb_select(id, qualifier, name, pt, ctx) {
            return t;
        }
        let path = matches!(self.ast.tree(qualifier), S::Ident { .. } | S::Select { .. });
        let text = self.text(name.name).to_owned();
        let mode = ctx.mode.within(Mode::QUOTED_PATTERN);
        let mode = if path { mode.with(Mode::QUALIFIER) } else { mode };
        let apply = text == nme::APPLY && !name.is_type;
        let mode = if apply { mode.with(Mode::APPLY_QUALIFIER) } else { mode };
        let redundant = apply && matches!(pt, Pt::Fun(_));
        let mode = if redundant { mode.with(Mode::REDUNDANT_APPLY) } else { mode };
        let pattern = ctx.mode.is(Mode::PATTERN_TYPE) && self.ast.is_type(qualifier);
        let mode = if pattern { mode.with(Mode::PATTERN_TYPE) } else { mode };
        if !name.is_type {
            self.selected_members.insert(qualifier, SelectedMember { member: (name.name, pt), select: id });
        }
        let (mut qual, mut forced) = match self.late_views.take_forced(id) {
            Some((qual, view)) => (qual, Some(view)),
            None => {
                let entered = !name.is_type && self.enter_selection(qualifier, &text, pt);
                let qual = self.typed_qualifier(qualifier, name, ctx.with_mode(mode));
                self.leave_selection(entered);
                (qual, None)
            }
        };
        self.selected_members.remove(&qualifier);
        if self.is_probe_target(id) {
            return self.probe_selection(id, qual, ctx);
        }
        if self.selects_from_error(qual) {
            let error = self.u.intern_type(tasty::Type::Error);
            return self.tpd.node(T::Select { qualifier: qual, name }, self.ast.span(id), Some(error), None);
        }
        if apply && let Some(proxy) = self.proxy_applies.get_mut(&qual) {
            proxy.span = self.ast.span(id);
            return qual;
        }
        if redundant && self.is_unapplied_method(qual) {
            self.tpd.get_mut(qual).span = self.ast.span(id);
            return qual;
        }
        if name.is_type && self.is_aliased_param_member(qual, &text) {
            return self.unsupported(id, "type member a parameter refines as an alias");
        }
        if self.is_signature_polymorphic_call(qual) {
            if text != nme::AS_INSTANCE_OF {
                self.signature_polymorphic_selected(qual);
            } else if let Err(what) = self.signature_polymorphic_cast(qual, pt) {
                return self.unsupported(id, what);
            }
        }
        if let Some(what) = self.unreduced_qualifier(qual) {
            return self.unsupported(id, what);
        }
        let (mut converted, mut widened, mut tupled, mut defined, mut healed, mut lifted) =
            (false, false, false, false, false, false);
        let (mut completed, mut deferred, mut instantiated, mut retried) = (false, None, false, false);
        let before = self.u.refused_lookups();
        let (qual_tpe, syms) = loop {
            let qual_tpe = self.selected_qualifier_type(qual, instantiated);
            let syms: Vec<SymbolId> = self
                .type_members_in(qual_tpe, &text, ctx)
                .into_iter()
                .filter(|&s| self.u.is_type_symbol(s) == name.is_type)
                .collect();
            if let Some(refused) = self.lookup_refusal(id, before) {
                return refused;
            }
            if syms.is_empty() && !instantiated {
                instantiated = true;
                if self.instantiates_selected(qual) {
                    continue;
                }
            }
            if syms.is_empty() && !completed {
                completed = true;
                if self.complete_named_type_members(qual_tpe, qual_tpe) {
                    continue;
                }
            }
            if syms.is_empty() && self.needs_joint_member(qual_tpe, &text, name.is_type) {
                return self.unsupported(id, "intersection member of an intersected type");
            }
            let late = forced.is_none() && !retried && !name.is_type && self.late_views.is_call(id);
            if late && !syms.is_empty() {
                deferred = self.deferred_view((qual, qual_tpe), &syms, &text, pt, ctx);
            }
            if !syms.is_empty()
                && !retried
                && !name.is_type
                && let Some(view) = match forced.take() {
                    Some(view) => Some(view),
                    None => match (self.shaped_args_view(qual, (qual_tpe, &syms), &text, pt, ctx))
                        .or_else(|| self.named_args_view(qual, (qual_tpe, &syms), &text, pt, ctx))
                    {
                        Some(view) => Some(view),
                        None if late => None,
                        None => self.qualifier_view(qual, (qual_tpe, &syms), &text, pt, ctx),
                    },
                }
            {
                match view {
                    QualifierView::Converted(q) => (qual, converted, retried) = (q, true, true),
                    QualifierView::Implicit(c) => {
                        return self.implicit_extension_select(id, qual, c, name, pt, ctx);
                    }
                    QualifierView::Extension => {
                        let call = self.extension_or_view_select(id, qual, name, pt, ctx);
                        let span = self.ast.span(id);
                        self.tpd.get_mut(call).span = span.to_synthetic();
                        return call;
                    }
                }
                continue;
            }
            if !syms.is_empty()
                && !converted
                && !name.is_type
                && text != nme::CONSTRUCTOR
                && !self.has_selectable(&syms, qual_tpe, &text, ctx)
            {
                if self.extension_visible(&text, ctx) && !self.extensions_reject(qual, &text, pt, ctx) {
                    return self.extension_or_view_select(id, qual, name, pt, ctx);
                }
                if let Ok(Some(Viewed::Converted(q))) = self.viewed(qual, Goal::Member(&text), ctx) {
                    (qual, converted, deferred) = (q, true, None);
                    continue;
                }
            }
            if !syms.is_empty() || converted || name.is_type {
                break (qual_tpe, syms);
            }
            if let Some(cast) = self.java_null_stripped(qual) {
                qual = cast;
                continue;
            }
            if !lifted && let Some(q) = self.lifted_to_this(qual, &text, ctx) {
                (qual, lifted) = (q, true);
                continue;
            }
            if let Some(apply) = self.poly_function_select(id, qual, qual_tpe, name) {
                return apply;
            }
            if let Some(structural) = self.structural_select(id, (qual, qual_tpe), (name, pt), ctx) {
                return structural;
            }
            if let Some(proxy) = self.selected_proxy(id, (qual, qual_tpe), name, pt, ctx) {
                return proxy;
            }
            if let Some(element) = self.named_tuple_select(id, qual, name, pt, ctx) {
                return element;
            }
            if !tupled && let Some(q) = self.small_generic_tuple(qual) {
                (qual, tupled) = (q, true);
                continue;
            }
            if let Some(case) = self.widened_enum_case(qual) {
                qual = case;
                widened = true;
                continue;
            }
            qual = self.captured_selection(qual, &text, pt, ctx);
            if self.extension_visible(&text, ctx)
                && !(self.extensions_reject(qual, &text, pt, ctx)
                    && self.implicit_member_found(qual, &text, ctx))
            {
                if self.extension_ambiguous(&text, ctx)
                    && let Ok(Some(Viewed::Extension(c))) = self.viewed(qual, Goal::of_select(&text, pt), ctx)
                {
                    return self.implicit_extension_select(id, qual, c, name, pt, ctx);
                }
                return self.extension_or_view_select(id, qual, name, pt, ctx);
            }
            match self.viewed(qual, self.selection_goal(id, &text, pt), ctx) {
                Ok(None) if !healed && self.gadt.narrowing(self.u) => {
                    (qual, healed) = (self.gadt_healed(qual).unwrap_or(qual), true);
                    continue;
                }
                Ok(Some(Viewed::Converted(q))) => qual = q,
                Ok(Some(Viewed::Extension(c))) => {
                    return self.implicit_extension_select(id, qual, c, name, pt, ctx);
                }
                Ok(None) if !defined && self.defined_fail_bottom(qual_tpe).is_some() => {
                    defined = true;
                    continue;
                }
                Ok(None) if !widened => {
                    let dynamic = self.try_dynamic(id, qual, name, pt, ctx);
                    let dynamic = dynamic.or_else(|| self.selectable_field(id, (qual, qual_tpe), name, ctx));
                    return dynamic.unwrap_or_else(|| self.member_not_found(id, qual, name, ctx));
                }
                Ok(None) => return self.member_not_found(id, qual, name, ctx),
                Err(what) => return self.unsupported(id, what),
            }
            converted = true;
        };
        if let Some(d) = deferred {
            self.late_views.defer(id, d);
        }
        if let Some(error) = self.unstable_type_prefix(id, (qual, qual_tpe), name, syms.is_empty(), ctx) {
            return error;
        }
        let qual_tpe = self.type_selection_prefix(qual_tpe, name);
        if let Some(projection) = self.refined_projection(id, qual, qual_tpe, name) {
            return projection;
        }
        if let Some(refined) = self.refined_member(id, (qual, qual_tpe), name, (&syms, widened), ctx) {
            return refined;
        }
        if syms.is_empty() && !converted {
            return self.member_not_found(id, qual, name, ctx);
        }
        if syms.is_empty() {
            let structural = self.structural_select(id, (qual, qual_tpe), (name, pt), ctx);
            return structural.unwrap_or_else(|| self.unsupported(id, MEMBER_NOT_FOUND));
        }
        let syms = self.accessible_or_inherited(syms, qual_tpe, &text, ctx);
        let sym = match self.chosen_or_viewed(id, (&syms, qual_tpe), pt, ctx) {
            Chosen::Sym(sym) => self.jdk_inherited(sym),
            Chosen::Unchosen(e)
                if matches!(e.what, NO_APPLICABLE | NO_SIZE) && !(converted || widened || tupled) =>
            {
                return self.unmatched_select((id, qual), (&syms, qual_tpe), &text, (pt, ctx), e.what);
            }
            Chosen::Unchosen(e) => return self.unchosen(id, e.what, pt),
            Chosen::Viewed => return self.typed_select(id, qualifier, name, pt, ctx),
        };
        if let Some(error) = self.inaccessible_constructor(id, sym, qual_tpe, ctx) {
            return error;
        }
        let typed = self.accessors.is_receiver_select(id);
        if !converted && !typed && !self.is_accessible_from(sym, Some(qual_tpe), ctx) {
            if let Some(structural) = self.structural_select(id, (qual, qual_tpe), (name, pt), ctx) {
                return structural;
            }
            if self.extension_visible(&text, ctx) && !self.extensions_reject(qual, &text, pt, ctx) {
                return self.extension_or_view_select(id, qual, name, pt, ctx);
            }
            if let Some(dynamic) = self.try_dynamic_inaccessible(id, qual, name, pt, ctx) {
                return dynamic;
            }
            match self.view_select(id, qual, name, pt, ctx) {
                Ok(Some(viewed)) => return viewed,
                Ok(None) => return self.inaccessible_select(id, qual_tpe, name, &syms, ctx),
                Err(what) => return self.unsupported(id, what),
            }
        }
        let checked = match typed {
            true => self.check_synthetic_reference(sym, Some(qual_tpe), ctx),
            false => self.check_reference(sym, Some(qual_tpe), ctx),
        };
        if let Err(what) = checked.and_then(|()| self.check_erased_reference(sym, pt, ctx)) {
            return self.unsupported(id, what);
        }
        if let Err(what) = self.check_value(sym, name, pt, ctx) {
            let Some(object) = self.package_object_value(sym, ctx) else { return self.unsupported(id, what) };
            let mode = ctx.mode.with(Mode::QUALIFIER);
            let path = self.typed_select(id, qualifier, name, Pt::Any, ctx.with_mode(mode));
            let span = self.ast.span(id);
            return self.build().select(path, object, span);
        }
        let new = matches!(self.tpd.tree(qual), T::New { .. });
        if let Err(what) = self.check_protected_path(sym, qual_tpe, new, ctx) {
            return self.unsupported(id, what);
        }
        if let Some(projection) = self.typed_projection(id, (qualifier, qual), qual_tpe, (sym, name)) {
            return projection;
        }
        if text == nme::DEFERRED && self.u.full_name(sym).starts_with("scala.compiletime.") {
            return self.unsupported(id, "deferred given");
        }
        if self.is_staging_method(sym) && !matches!(self.ast.tree(qualifier), S::TypedSplice { .. }) {
            return self.unsupported(id, STAGING_REFERENCE);
        }
        if !name.is_type {
            self.complete(sym);
        }
        let prefix = match self.constrain_union_prefix(qual, qual_tpe, ctx) {
            Ok(prefix) => prefix,
            Err(what) => return self.unsupported(id, what),
        };
        let tpe = self.ref_type(Some(prefix), sym);
        let span = self.ast.span(id);
        let select = self.tpd.node(T::Select { qualifier: qual, name }, span, Some(tpe), Some(sym));
        self.fold_select(select, &text);
        self.check_array_select(select, qual_tpe, sym);
        select
    }
}
