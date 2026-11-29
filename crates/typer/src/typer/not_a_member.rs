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
use tasty::tags::{OBJECT, OPAQUE};
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// The classes whose members dotty's selection finds otherwise or tries further.
const SPECIAL_SITES: [&str; 5] =
    ["scala.Dynamic", "scala.Selectable", crate::defn::TUPLE, "scala.Nothing", "scala.Null"];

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

    /// The class of the members of `qual_tpe` and its widened type, if a class type whose members
    /// dotty finds as the universe does and whose type arguments are concrete.
    pub fn member_site(&mut self, qual_tpe: TypeId) -> Option<(SymbolId, TypeId)> {
        let t = self.zonk(qual_tpe);
        let site = self.u.widen(t);
        let dealiased = self.u.dealias(site);
        let class = self.types().direct_class(dealiased)?;
        if self.is_named_package_object(class) {
            return None;
        }
        for special in SPECIAL_SITES {
            if self.resolve_full_name(special, true).is_some_and(|s| self.u.derives_from(class, s)) {
                return None;
            }
        }
        let mut parts = Vec::new();
        self.u.map_type(site, &mut |_, part| {
            parts.push(part);
            None
        });
        let shown = |t: &mut Self, part| is_concrete_part(t.u, part) && t.shown_as_dotty(part);
        parts.into_iter().all(|part| shown(self, part)).then_some((class, site))
    }

    /// Whether `show_user` shows type reference `part` as dotty's error messages do: by its name
    /// alone, through objects from the root package, or a `java` or `javax` class by its full
    /// name (`java.util.Date`).
    pub fn shown_as_dotty(&mut self, part: TypeId) -> bool {
        let sym = match *self.u.ty(part) {
            Type::Sym(_, s) => s,
            Type::TypeRef(p, n) => match self.u.resolve(p, n, true) {
                Some(s) => s,
                None => return false,
            },
            _ => return true,
        };
        if !matches!(self.u.symbol(sym).kind, Kind::Class | Kind::Type) {
            return true;
        }
        let text = self.u.show_user(part);
        if !text.strip_suffix(".type").unwrap_or(&text).contains('.') {
            return true;
        }
        let mut owner = self.u.symbol(sym).owner;
        while let Some(o) = owner {
            let s = self.u.symbol(o);
            match s.kind {
                Kind::Package => {
                    return o == self.u.root() || is_jdk_full_name(&self.u.full_name(sym), &text);
                }
                Kind::Class if s.flags.has(OBJECT) => owner = s.owner,
                _ => return false,
            }
        }
        false
    }
}

/// Whether `text` is `full`, the full name of a class of a `java` or `javax` package.
fn is_jdk_full_name(full: &str, text: &str) -> bool {
    text == full && (full.starts_with("java.") || full.starts_with("javax."))
}

/// Whether type `part` is a class, an alias, a package, an object, `this` or a constant, applied
/// or not.
pub fn is_concrete_part(u: &mut Universe, part: TypeId) -> bool {
    let sym = match *u.ty(part) {
        Type::Sym(_, s) => s,
        Type::TypeRef(p, n) => match u.resolve(p, n, true) {
            Some(s) => s,
            None => return false,
        },
        Type::TermRef(p, n) => match u.resolve(p, n, false) {
            Some(s) if matches!(u.symbol(s).kind, Kind::Package | Kind::Val) => s,
            _ => return false,
        },
        Type::Applied(..) | Type::Package(_) | Type::This(_) | Type::NoPrefix => return true,
        Type::Constant(..) | Type::Str(_) => return true,
        _ => return false,
    };
    match u.symbol(sym).kind {
        Kind::Class | Kind::Package => true,
        Kind::Val => u.symbol(sym).flags.has(OBJECT),
        Kind::Type => {
            let info = u.info(sym);
            !u.symbol(sym).flags.has(OPAQUE) && u.bounds(info).is_none()
        }
        _ => false,
    }
}
