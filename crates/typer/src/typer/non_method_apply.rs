// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Applications of a value without `apply` (dotty's `MethodDoesNotTakeParameters` from
//! `adaptToArgs`), reported once no extension method or implicit view supplies one.

use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::flags as f;
use syntax::ast::{NodeId, Tree};
use tasty::Kind;
use tasty::tags::{LAZY, MUTABLE, OBJECT, TRANSPARENT};

impl Typer<'_> {
    /// For application `id` of `fun`, typed as `f` without `apply`, to the arguments of `proto`:
    /// `f.apply` on `f` cast to its GADT approximation (dotty's `tryGadt` in the `typedSelect` of
    /// `tryInsertApplyOrImplicit`), else the error or refusal.
    pub fn non_method_applied(
        &mut self,
        (id, fun): (NodeId, NodeId),
        f: TNodeId,
        proto: usize,
        ctx: Ctx,
    ) -> Result<TNodeId, TNodeId> {
        if let Some(healed) = self.gadt_healed(f)
            && let Ok(applied) = self.with_apply(healed, Pt::Fun(proto), ctx)
        {
            return Ok(applied);
        }
        let n = self.protos[proto].args.len();
        Err(match self.does_not_take_parameters(fun, f, n, ctx) {
            Some(error) => error,
            None => self.refusing_only(|t| t.unsupported(id, super::report::NON_METHOD)),
        })
    }

    /// `MethodDoesNotTakeParameters` for the application of reference `fun`, typed as `f`, to
    /// `n` arguments: a value, a parameter or a method other than a transparent inline one, as
    /// `box(1)` and `make[Int](1)` for `def make[T]: Box`; `None` where an
    /// extension method or a view may give the qualifier another member of the name, as
    /// `extension (c: C) def n(i: Int)` for `c.n(1)`, or dotty may word it otherwise.
    fn does_not_take_parameters(&mut self, fun: NodeId, f: TNodeId, n: usize, ctx: Ctx) -> Option<TNodeId> {
        self.member_site(self.tpd.tpe(f))?;
        let (reference, typed) = match (self.ast.tree(fun), self.tpd.tree(f)) {
            (Tree::TypeApply { fun: inner, .. }, T::TypeApply { fun: typed, .. }) => (*inner, *typed),
            _ => (fun, f),
        };
        if n == 0 || !matches!(self.ast.tree(reference), Tree::Ident { .. } | Tree::Select { .. }) {
            return None;
        }
        let s = self.tpd.sym(typed)?;
        let source = self.syms.flags.get(&s).copied().unwrap_or_default();
        let sym = self.u.symbol(s);
        let plain = !sym.flags.has(OBJECT) && !sym.flags.has(LAZY) && !sym.flags.has(MUTABLE);
        let transparent = sym.flags.has(TRANSPARENT) || source.is(f::TRANSPARENT);
        let kind = match sym.kind {
            Kind::Val if plain && !source.is(f::LAZY) && !source.is(f::MUTABLE) && reference == fun => {
                "value"
            }
            Kind::Param if reference == fun => "parameter",
            Kind::Def if !self.u.is_constructor(s) && !transparent => "method",
            _ => return None,
        };
        let (name, owner) = (sym.name.clone(), sym.owner?);
        let supplied = match *self.tpd.tree(typed) {
            T::Select { qualifier, .. } => {
                self.extension_visible(&name, ctx) || self.may_view_member_of(qualifier, &name, ctx)
            }
            _ => matches!(self.ast.tree(reference), Tree::Select { .. }),
        };
        if supplied || name.contains('$') {
            return None;
        }
        let location = match self.u.symbol(owner).kind {
            Kind::Def | Kind::Val => String::new(),
            _ if kind == "parameter" => return None,
            _ => self.location(owner)?,
        };
        Some(self.error(fun, super::errors::does_not_take_parameters(&format!("{kind} {name}{location}"))))
    }
}
