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
use tasty::tags::TRANSPARENT;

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
        Err(match self.does_not_take_parameters(fun, f, ctx) {
            Some(error) => error,
            None => self.refusing_only(|t| t.unsupported(id, super::report::NON_METHOD)),
        })
    }

    /// `MethodDoesNotTakeParameters` for the application of `fun`, typed as `f`, as `box(1)` of
    /// `val box: Box`, `O()` of an object `O` or `g(1)(2)` of `def g(x: Int): Int`. `None` where
    /// an extension method or a view may give the qualifier another member of the name, as
    /// `extension (c: C) def n(i: Int)` for `c.n(1)`, for a transparent inline macro that does not
    /// run, whose expansion may take the arguments, and for a type that is no class type, whose
    /// members the typer may not find, as `{ def apply(x: Int): Int }`.
    fn does_not_take_parameters(&mut self, fun: NodeId, f: TNodeId, ctx: Ctx) -> Option<TNodeId> {
        let tpe = self.tpd.tpe(f);
        let tpe = self.zonk(tpe);
        let widened = self.u.widen(tpe);
        let dealiased = self.u.dealias(widened);
        self.types().direct_class(dealiased)?;
        if self.after_refusal() {
            return None;
        }

        let (reference, typed) = match (self.ast.tree(fun), self.tpd.tree(f)) {
            (Tree::TypeApply { fun: inner, .. }, T::TypeApply { fun: typed, .. }) => (*inner, *typed),
            _ => (fun, f),
        };
        let sym = self.tpd.sym(self.tpd.meth_part(typed));
        if let Some(s) = sym {
            let source = self.syms.flags.get(&s).copied().unwrap_or_default();
            let transparent = self.u.symbol(s).flags.has(TRANSPARENT) || source.is(f::TRANSPARENT);
            if transparent && !self.is_transparent_inline(s) {
                return None;
            }
        }
        let supplied = match *self.tpd.tree(typed) {
            T::Select { qualifier, name } => {
                let name = self.text(name.name).to_owned();
                self.extension_visible(&name, ctx) || self.may_view_member_of(qualifier, &name, ctx)
            }
            T::Ident { .. } => matches!(self.ast.tree(reference), Tree::Select { .. }),
            _ => false,
        };
        if supplied {
            return None;
        }

        let shown = sym.map_or_else(|| "expression".to_owned(), |s| self.shown_located(s));
        let more = matches!(self.tpd.tree(f), T::Apply { .. });
        Some(self.error(fun, super::errors::does_not_take_parameters(&shown, more)))
    }
}
