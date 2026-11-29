// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Selections of a member the qualifier's type lacks (dotty's `NotAMember`), reported where
//! dotty finds no member, conversion or extension either and adds no addendum.

use super::Typer;
use super::not_found::{path_to, uncertain_edge};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::tree::NumberKind;
use syntax::ast::{Attrs, NodeId, TName, Tree};
use tasty::tags::OBJECT;
use tasty::{SymbolId, Type, TypeId};

/// Why a selection of a member that neither the type nor a conversion or extension gives is
/// refused.
pub const MEMBER_NOT_FOUND: &str = "member not found";

impl Typer<'_> {
    /// `not_a_member`, else refused as a missing member.
    pub fn member_not_found(&mut self, id: NodeId, qual: TNodeId, name: TName, ctx: Ctx) -> TNodeId {
        if let Some(site) = self.hidden_package_site(qual, name) {
            let text = self.text(name.name).to_owned();
            return self.error(id, super::errors::not_a_member(&text, false, &site, ""));
        }
        self.not_a_member(id, qual, name, ctx).unwrap_or_else(|| self.unsupported(id, MEMBER_NOT_FOUND))
    }

    /// The package, shown, whose member `name` selected from `qual` is a package hidden from the
    /// JVM's class path (`scala.scalanative`), which no member of the package's is named close to.
    fn hidden_package_site(&mut self, qual: TNodeId, name: TName) -> Option<String> {
        let Type::Package(p) = *self.u.ty(self.tpd.tpe(qual)) else { return None };
        let text = self.text(name.name).to_owned();
        (!name.is_type && self.u.is_hidden_package(p, &text)).then(|| self.u.full_name(p))
    }

    /// `NotAMember` for selection `id` of `name` from term `qual` in `ctx`, whose type has no
    /// such member, an error tree; `None` where dotty may still find, convert or
    /// extend it, words the message otherwise, or types trees that typing skips after the error.
    pub fn not_a_member(&mut self, id: NodeId, qual: TNodeId, name: TName, ctx: Ctx) -> Option<TNodeId> {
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
        if type_qual {
            return None;
        }
        let qual_tpe = self.tpd.tpe(qual);
        let qual_tpe = self.widen_if_unstable(qual_tpe);
        let text = self.text(name.name).to_owned();
        let plain = text.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && text.chars().any(|c| c != '_');
        if !plain
            || matches!(&*text, nme::VALUES | nme::VALUE_OF)
            || !matches!(self.ast.tree(id), Tree::Select { .. })
            || self.ast.attrs(id).contains(Attrs::MULTI_LINE_INFIX)
            || ctx.mode.is(Mode::PATTERN)
            || self.u.symbol(ctx.owner).name == nme::CONSTRUCTOR
            || !self.certain_path(id, ctx)
        {
            return None;
        }
        let (class, site) = self.member_site(qual_tpe)?;
        let checked = self.in_checked_code(id);
        let suggested = !name.is_type && self.may_supply((class, site), &text, ctx);
        if suggested && (!checked || self.may_extend_or_view((class, site), &text, ctx)) {
            return None;
        }
        let path = self.zonk(qual_tpe);
        let (hint, shown) =
            (self.member_hint(class, path, &text, name.is_type, ctx), self.site_shown(class, site));
        if let (false, Some(hint), Some(shown)) = (suggested, &hint, &shown) {
            return Some(self.error(id, super::errors::not_a_member(&text, name.is_type, shown, hint)));
        }
        if !checked {
            return None;
        }
        let shown = self.u.show_user(site);
        let error = self.error(id, super::errors::not_a_member(&text, name.is_type, &shown, ""));
        self.unlisted_messages();
        Some(error)
    }

    /// Shows the type of a qualifier of class `class`, `site`, as dotty's `NotAMember` does.
    fn site_shown(&mut self, class: SymbolId, site: TypeId) -> Option<String> {
        Some(match self.u.symbol(class).flags.has(OBJECT) {
            true => format!("object {}", self.u.show_user(site).strip_suffix(".type")?),
            false => self.u.show_user(site),
        })
    }

    /// Whether the trees from the outermost definition enclosing `id` down to it are typed as
    /// dotty types them, function parts of applications to literals included; in the code of
    /// `typeChecks`, from its root.
    fn certain_path(&mut self, id: NodeId, ctx: Ctx) -> bool {
        let root = match self.checked_code {
            Some((root, _)) if self.in_checked_code(id) => Some(root),
            _ => self.enclosing_definition(id, ctx),
        };
        let Some(root) = root else { return false };
        let mut path = Vec::new();
        if !path_to(self.ast, root, id, &mut path) {
            return false;
        }
        path.windows(2).all(|w| match *self.ast.tree(w[0]) {
            Tree::Apply { fun, args } if fun == w[1] => {
                self.ast.items(args).iter().all(|&a| self.is_literal(a))
            }
            _ => !uncertain_edge(self.ast, w),
        })
    }

    /// Whether `t` is a literal, a decimal number one of at most nine digits.
    fn is_literal(&self, t: NodeId) -> bool {
        match self.ast.tree(t) {
            Tree::Literal { .. } => true,
            Tree::Number { digits, kind: NumberKind::Whole(10) } => {
                digits.len() <= 9 && digits.bytes().all(|b| b.is_ascii_digit())
            }
            _ => false,
        }
    }
}
