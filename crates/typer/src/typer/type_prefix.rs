// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Prefixes of type selections `p.T` and imports, which are stable paths (dotty's `checkStable`).

use super::Typer;
use super::stability::is_stable_path;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, TName};
use tasty::{Kind, Type, TypeId};

/// The use of a prefix in the `NotAPath` message of a type selection `p.T`.
pub const TYPE_PREFIX: &str = "type prefix";

/// The use of a prefix in the `NotAPath` message of an import `import p.x`.
pub const IMPORT_PREFIX: &str = "import prefix";

impl Typer<'_> {
    /// Reports `NotAPath` where `qual`, used as `usage` (`TYPE_PREFIX`, `IMPORT_PREFIX`), is not a
    /// stable path, as a by-name parameter `z` in `z.T` or a `var` (dotty's `checkStable`).
    pub fn check_stable_prefix(&mut self, qual: TNodeId, usage: &str, ctx: Ctx) {
        if self.is_unstable_prefix(qual, ctx) {
            self.report_unstable_prefix(qual, usage);
        }
    }

    /// Reports `NotAPath` for type selection `id` of `name` from `qual` of type `pre` where `qual`
    /// is not a stable path and the member exists: `z.T` of a by-name parameter `z`; dotty's
    /// `NotAMember` as the result where it does not (`missing`): `f.T` of a method `f(x: Int)`
    /// (dotty's `typedSelectWithAdapt`).
    pub fn unstable_type_prefix(
        &mut self,
        id: NodeId,
        (qual, pre): (TNodeId, TypeId),
        name: TName,
        missing: bool,
        ctx: Ctx,
    ) -> Option<TNodeId> {
        if !name.is_type || !self.is_unstable_prefix(qual, ctx) {
            return None;
        }
        let text = self.text(name.name).to_owned();
        if missing && self.u.lookup_refined(pre, &text).is_none() {
            return Some(self.member_not_found(id, qual, name, ctx));
        }
        self.report_unstable_prefix(qual, TYPE_PREFIX);
        None
    }

    /// Gives `pre`, the type of the qualifier of a selection of `name`, as the prefix of the
    /// selected type: `x.type` for `x.type @unchecked` in `(x.type @unchecked)#C`, a capture set
    /// kept; `pre` for a term `name` and other types.
    pub fn type_selection_prefix(&mut self, pre: TypeId, name: TName) -> TypeId {
        let mut path = pre;
        while let Some((inner, annot)) = self.u.annotated(path)
            && !self.u.is_capture_set(annot)
        {
            path = inner;
        }
        match name.is_type && is_stable_path(self.u, path) {
            true => path,
            false => pre,
        }
    }

    /// Whether `qual` is not a stable path, as `checkStable` checks it.
    pub fn is_unstable_prefix(&mut self, qual: TNodeId, ctx: Ctx) -> bool {
        let tpe = self.tpd.tpe(qual);
        !(self.tpd.sym(qual).is_some_and(|q| self.u.is_type_symbol(q))
            || self.tpd.is_type_tree(qual)
            || self.is_stable_path(qual)
            || is_stable_path(self.u, tpe)
            || self.is_capability(qual, ctx)
            || matches!(self.u.ty(tpe), Type::Error))
    }

    /// Reports `NotAPath` for `qual`, not a stable path, used as `usage`.
    pub fn report_unstable_prefix(&mut self, qual: TNodeId, usage: &str) {
        let tpe = self.tpd.tpe(qual);
        let inline = self.tpd.sym(qual).filter(|&s| {
            let sym = self.u.symbol(s);
            sym.kind == Kind::Param && sym.flags.has(tasty::tags::INLINE)
        });
        let name = inline.map(|s| self.u.symbol(s).name.clone());
        let by_name = self.term_symbol(tpe).is_some_and(|s| {
            let info = self.u.info(s);
            self.u.by_name(info).is_some() || self.u.symbol(s).kind == Kind::Def
        });
        let found = if by_name { None } else { self.found_text(tpe) };
        let shown = found.unwrap_or_else(|| self.singleton_text(tpe));
        let span = self.tpd.span(qual);
        self.error_at(span, super::errors::not_a_path(&shown, usage, name.as_deref()));
    }

    /// Singleton `t` shown with the type of the term it refers to, `(z : => Box)`, a member
    /// selected on a class type as `(Outer#b : Box)`, or `t` as `show_user` shows it if not a
    /// singleton.
    fn singleton_text(&mut self, t: TypeId) -> String {
        let shown = self.u.show_user(t);
        let Some(path) = shown.strip_suffix(".type") else { return shown };
        let class_prefix = match *self.u.ty(t) {
            Type::Sym(Some(p), s) => match *self.u.ty(p) {
                Type::Sym(_, c) if self.u.is_class(c) && !self.u.is_module_class(c) => Some((p, s)),
                _ => None,
            },
            _ => None,
        };
        let path = match class_prefix {
            Some((p, s)) => format!("{}#{}", self.u.show_user(p), self.u.symbol(s).name),
            None => path.to_string(),
        };
        let (underlying, def) = match self.term_symbol(t) {
            Some(s) => (self.u.info(s), self.u.symbol(s).kind == Kind::Def),
            None => (self.u.widen(t), false),
        };
        let shown = self.u.show_user(underlying);
        match def && !matches!(self.u.ty(underlying), Type::Method { .. } | Type::Poly { .. }) {
            true => format!("({path} : => {shown})"),
            false => format!("({path} : {shown})"),
        }
    }
}
