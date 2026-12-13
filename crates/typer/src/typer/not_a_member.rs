// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Selections of a member the qualifier's type lacks (dotty's `NotAMember`, E008), reported once
//! neither a conversion nor an extension gives it.

use super::Typer;
use super::implicits::Goal;
use super::type_mismatch::UNSHOWN;
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, TName};
use tasty::tags::OBJECT;
use tasty::{SymbolId, Type, TypeId};

/// Why a selection of a member that neither the type nor a conversion or extension gives is
/// refused.
pub const MEMBER_NOT_FOUND: &str = "member not found";

/// What dotty adds to `NotAMember` for a qualifier whose type derives from `Dynamic`.
const DYNAMIC_ADDENDUM: &str = "\npossible cause: maybe a wrong Dynamic method signature?";

impl Typer<'_> {
    /// Reports `NotAMember` for selection `id` of `name` from `qual` in `ctx`, which neither the
    /// type of `qual` nor a conversion or extension gives (dotty's `typedSelect` once
    /// `tryExtensionOrConversion` failed): `List((1, 2)).x`. A member of a package hidden from the
    /// JVM's class path, `new T` of a type parameter and a `Dynamic` qualifier without
    /// `selectDynamic` get dotty's text for them, one of `Nothing` a mismatch. Refuses a selection
    /// in a pattern or an extractor, which an alias may still type, from a type, of a member
    /// `opaque_bound_declares`, from a match type that may still reduce or an operation the typer
    /// does not evaluate, and after a refusal (`after_refusal`).
    pub fn member_not_found(&mut self, id: NodeId, qual: TNodeId, name: TName, ctx: Ctx) -> TNodeId {
        if self.after_refusal() {
            return self.unsupported(id, MEMBER_NOT_FOUND);
        }
        if let Some(site) = self.hidden_package_site(qual, name) {
            let text = self.text(name.name).to_owned();
            return self.error(id, super::errors::not_a_member(&text, false, &site, ""));
        }
        if let Some(error) = self.dynamic_not_a_member(id, qual, name, ctx) {
            return error;
        }
        self.not_a_member(id, qual, name, ctx).unwrap_or_else(|| self.unsupported(id, MEMBER_NOT_FOUND))
    }

    /// `NotAMember` with dotty's addendum for a `Dynamic` qualifier, for selection `id` of term
    /// `name` from `qual`, whose type derives from `Dynamic`: `new Foo().baz` where `class Foo
    /// extends Dynamic` lacks `selectDynamic`; the selection of `selectDynamic` stands for `.baz`.
    fn dynamic_not_a_member(&mut self, id: NodeId, qual: TNodeId, name: TName, ctx: Ctx) -> Option<TNodeId> {
        if name.is_type
            || ctx.mode.is(Mode::PATTERN)
            || self.u.symbol(ctx.owner).name == nme::CONSTRUCTOR
            || !self.derives_dynamic(qual)
        {
            return None;
        }

        let qual_tpe = self.tpd.tpe(qual);
        let qual_tpe = self.widen_if_unstable(qual_tpe);
        let qual_tpe = self.zonk(qual_tpe);
        let site = self.u.widen(qual_tpe);
        let dealiased = self.u.dealias(site);
        let class = self.types().direct_class(dealiased)?;
        let shown = self.site_shown(class, site);
        let text = self.text(name.name).to_owned();
        Some(self.error(id, super::errors::not_a_member(&text, false, &shown, DYNAMIC_ADDENDUM)))
    }

    /// The package, shown, whose member `name` selected from `qual` is a package hidden from the
    /// JVM's class path (`scala.scalanative`), which no member of the package's is named close to.
    fn hidden_package_site(&mut self, qual: TNodeId, name: TName) -> Option<String> {
        let Type::Package(p) = *self.u.ty(self.tpd.tpe(qual)) else { return None };
        let text = self.text(name.name).to_owned();
        (!name.is_type && self.u.is_hidden_package(p, &text)).then(|| self.u.full_name(p))
    }

    /// `NotAMember` for selection `id` of `name` from term `qual` in `ctx`, whose type has no
    /// such member, an error tree, with dotty's "did you mean" hint where it is known, as it is
    /// not for a package or a type `member_site` does not take, as `Int | String`; `None` for the
    /// qualifiers `member_not_found` refuses. In the code of `typeCheckErrors`, the messages are
    /// not listed where the hint is not known or dotty may suggest an import.
    fn not_a_member(&mut self, id: NodeId, qual: TNodeId, name: TName, ctx: Ctx) -> Option<TNodeId> {
        let this = matches!(self.tpd.tree(qual), T::This { .. });
        let type_qual = !this && self.tpd.sym(qual).is_some_and(|q| self.u.is_type_symbol(q))
            || matches!(
                self.tpd.tree(qual),
                T::TypeTree { .. }
                    | T::SingletonTypeTree { .. }
                    | T::AppliedTypeTree { .. }
                    | T::RefinedTypeTree { .. }
                    | T::ByNameTypeTree { .. }
            );
        if type_qual || ctx.mode.is(Mode::PATTERN) || ctx.mode.is(Mode::EXTRACTOR) {
            return None;
        }
        let qual_tpe = self.tpd.tpe(qual);
        let qual_tpe = self.widen_if_unstable(qual_tpe);
        let text = self.text(name.name).to_owned();
        if text == nme::CONSTRUCTOR {
            return self.no_constructor(id, qual_tpe);
        }

        let path = self.zonk(qual_tpe);
        let Some((class, site)) = self.member_site(path) else {
            let site = self.u.widen(path);
            if self.u.class_symbol(site) == Some(self.u.defn().nothing) {
                return Some(self.member_of_nothing(qual, &text));
            }
            if self.opaque_bound_declares(site, &text)
                || self.is_ground_match(site)
                || self.has_unevaluated_op(site)
            {
                return None;
            }
            let shown = match *self.u.ty(site) {
                Type::Package(p) => Some(self.u.full_name(p).to_string()),
                _ => Some(self.u.show_user(site)).filter(|s| !UNSHOWN.iter().any(|u| s.contains(u))),
            };
            let shown = shown.unwrap_or_else(|| "the type of the qualifier".to_owned());
            let error = self.error(id, super::errors::not_a_member(&text, name.is_type, &shown, ""));
            self.unlisted_messages();
            return Some(error);
        };
        let hint = self.member_hint(class, path, &text, name.is_type, ctx);
        let shown = self.site_shown(class, site);
        let missing = text.strip_suffix('$').unwrap_or(&text);
        let message =
            super::errors::not_a_member(missing, name.is_type, &shown, hint.as_deref().unwrap_or(""));
        let error = self.error(id, message);
        let suggested = |t: &mut Self| {
            let goal = Goal::Member(&text);
            !name.is_type && t.any_root_member(ctx, |t, d| t.may_view(d, class, goal))
        };
        if self.in_checked_code(id) && (hint.is_none() || suggested(self)) {
            self.unlisted_messages();
        }
        Some(error)
    }

    /// Whether the upper bound of `site`, an opaque type applied to arguments, declares term `name`
    /// in a refinement, which the typer does not select, as `Pointer[AnyRef { def boom(): Int }]`
    /// with `opaque type Pointer[S] <: S = S`.
    fn opaque_bound_declares(&mut self, site: TypeId, name: &str) -> bool {
        let Some((tycon, args)) = self.u.applied(site).map(|(f, a)| (f, a.to_vec())) else { return false };
        if !self.u.sym_of(tycon).is_some_and(|s| self.u.symbol(s).is_opaque()) {
            return false;
        }
        let name = self.u.intern_name(name);
        let upper = self.u.expand_upper(tycon, &args);
        upper.is_some_and(|b| self.u.term_refinement_named(b, name).is_some())
    }

    /// Reports the selection of member `name` from `qual` of type `Nothing` as dotty's mismatch
    /// with `?{ name: ? }`, as `(??? : Nothing).x`, and returns an error tree; without a report
    /// after an error, which may have left the type `Nothing`.
    fn member_of_nothing(&mut self, qual: TNodeId, name: &str) -> TNodeId {
        let span = self.tpd.span(qual);
        if !self.diags.has_errors() {
            let required = format!("?{{ {name}: ? }}");
            let mut msg = super::errors::type_mismatch("Nothing", &required);
            msg.text += &super::errors::too_unspecific_note(&required);
            self.diags.error_at(span.start(), span.end(), span.point(), msg);
        }
        self.error_tree(span)
    }

    /// Shows the type of a qualifier of class `class`, `site`, as dotty's `NotAMember` does.
    fn site_shown(&mut self, class: SymbolId, site: TypeId) -> String {
        let shown = self.u.show_user(site);
        match self.u.symbol(class).flags.has(OBJECT) {
            true => shown.strip_suffix(".type").map_or_else(|| shown.clone(), |o| format!("object {o}")),
            false => shown,
        }
    }
}
