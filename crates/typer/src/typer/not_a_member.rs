// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Selections of a member the qualifier's type lacks (dotty's `NotAMember`), reported where
//! dotty finds no member, conversion or extension either and adds no addendum but the one for
//! `Dynamic`.

use super::Typer;
use super::not_found::{path_to, uncertain_edge};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::tree::NumberKind;
use syntax::ast::{Attrs, NodeId, TName, Tree};
use tasty::tags::OBJECT;
use tasty::{Kind, SymbolId, Type, TypeId};

/// Why a selection of a member that neither the type nor a conversion or extension gives is
/// refused.
pub const MEMBER_NOT_FOUND: &str = "member not found";

/// What dotty adds to `NotAMember` for a qualifier whose type derives from `Dynamic`.
const DYNAMIC_ADDENDUM: &str = "\npossible cause: maybe a wrong Dynamic method signature?";

impl Typer<'_> {
    /// `not_a_member`, else refused as a missing member.
    pub fn member_not_found(&mut self, id: NodeId, qual: TNodeId, name: TName, ctx: Ctx) -> TNodeId {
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
    /// extends Dynamic` lacks `selectDynamic`; the selection of `selectDynamic` stands for
    /// `.baz`. `None` where the path to the selection written is not certain.
    fn dynamic_not_a_member(&mut self, id: NodeId, qual: TNodeId, name: TName, ctx: Ctx) -> Option<TNodeId> {
        if name.is_type
            || ctx.mode.is(Mode::PATTERN)
            || self.u.symbol(ctx.owner).name == nme::CONSTRUCTOR
            || !self.derives_dynamic(qual)
        {
            return None;
        }
        let origin = self.dynamic_origins.get(&id).copied().unwrap_or(id);
        if !matches!(self.ast.tree(origin), Tree::Select { .. }) || !self.certain_path(origin, ctx, true) {
            return None;
        }

        let qual_tpe = self.tpd.tpe(qual);
        let qual_tpe = self.widen_if_unstable(qual_tpe);
        let (class, site) = self.class_site(qual_tpe)?;
        let shown = self.site_shown(class, site)?;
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
        if text == nme::CONSTRUCTOR {
            return self.no_constructor(id, qual_tpe, ctx);
        }
        let plain = text.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && text.chars().any(|c| c != '_');
        if !plain
            || matches!(&*text, nme::VALUES | nme::VALUE_OF)
            || !matches!(self.ast.tree(id), Tree::Select { .. })
            || self.ast.attrs(id).contains(Attrs::MULTI_LINE_INFIX)
            || ctx.mode.is(Mode::PATTERN)
            || self.u.symbol(ctx.owner).name == nme::CONSTRUCTOR
            || !self.certain_path(id, ctx, false)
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

    /// Dotty's error for selection `id` of the constructor of `qual_tpe`, which has none, in
    /// `ctx`: `new T` of a type parameter `T` or of an abstract type member of `this`; `None`
    /// for other types or where the path to it is not certain.
    fn no_constructor(&mut self, id: NodeId, qual_tpe: TypeId, ctx: Ctx) -> Option<TNodeId> {
        if ctx.mode.is(Mode::PATTERN)
            || self.u.symbol(ctx.owner).name == nme::CONSTRUCTOR
            || !self.certain_path(id, ctx, false)
        {
            return None;
        }
        let t = self.zonk(qual_tpe);
        let prefix = match *self.u.ty(t) {
            Type::Sym(prefix, _) => prefix,
            Type::TypeRef(prefix, _) => Some(prefix),
            _ => return None,
        };
        let sym = self.u.sym_of(t)?;
        let abstract_member = self.u.symbol(sym).kind == Kind::Type
            && self.u.alias_of(sym).is_none()
            && prefix.is_some_and(|p| matches!(*self.u.ty(p), Type::This(_)));
        if self.u.symbol(sym).kind != Kind::TypeParam && !abstract_member {
            return None;
        }
        let shown = self.u.show_user(t);
        Some(self.error(id, format!("{shown} does not have a constructor")))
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
    /// `typeChecks`, from its root. For a `dynamic` call, also applications to literals passed
    /// by name and the left-hand sides of assignments of literals.
    pub fn certain_path(&mut self, id: NodeId, ctx: Ctx, dynamic: bool) -> bool {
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
                self.ast.items(args).iter().all(|&a| match self.ast.tree(a) {
                    Tree::NamedArg { arg, .. } if dynamic => self.is_literal(*arg),
                    _ => self.is_literal(a),
                })
            }
            Tree::Assign { lhs, rhs } if dynamic && lhs == w[1] => self.is_literal(rhs),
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
