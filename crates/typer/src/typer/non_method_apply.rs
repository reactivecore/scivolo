// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Applications of a value without `apply` (dotty's `MethodDoesNotTakeParameters` from
//! `adaptToArgs`), reported where no extension method or implicit view may supply one.

use super::implicits::Goal;
use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::flags as f;
use syntax::ast::{NodeId, Tree};
use tasty::tags::{EXTENSION, LAZY, MUTABLE, OBJECT, TRANSPARENT};
use tasty::{Kind, SymbolId, TypeId};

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
    /// `box(1)` and `make[Int](1)` for `def make[T]: Box`; `None` where dotty may still apply it
    /// or word it otherwise.
    pub fn does_not_take_parameters(
        &mut self,
        fun: NodeId,
        f: TNodeId,
        n: usize,
        ctx: Ctx,
    ) -> Option<TNodeId> {
        let site = self.unshown_member_site(self.tpd.tpe(f))?;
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
        let qualifier = match *self.tpd.tree(typed) {
            T::Select { qualifier, .. } => Some(self.unshown_member_site(self.tpd.tpe(qualifier))?),
            _ if matches!(self.ast.tree(reference), Tree::Select { .. }) => return None,
            _ => None,
        };
        if self.script_extends(nme::APPLY)
            || qualifier.is_some() && self.script_extends(&name)
            || self.visible_may_view(site.0, nme::APPLY, ctx)?
            || qualifier.map_or(Some(false), |q| self.visible_may_view(q.0, &name, ctx))?
            || name.contains('$')
            || self.may_view_to(site, nme::APPLY, ctx)?
            || qualifier.map_or(Some(false), |q| self.may_view_to(q, &name, ctx))?
        {
            return None;
        }
        let location = match self.u.symbol(owner).kind {
            Kind::Def | Kind::Val => String::new(),
            _ if kind == "parameter" => return None,
            _ => self.location(owner)?,
        };
        Some(self.error(fun, super::errors::does_not_take_parameters(&format!("{kind} {name}{location}"))))
    }

    /// Whether an implicit visible in `ctx` may give class `q` member `name`; `None` if they are
    /// not all known.
    fn visible_may_view(&mut self, q: SymbolId, name: &str, ctx: Ctx) -> Option<bool> {
        let groups = self.contextual_implicits(ctx, &mut |_, _| true).ok()?;
        Some(groups.into_iter().flatten().any(|c| self.may_view(c.sym, q, Goal::Member(name))))
    }

    /// Whether an extension method visible in `ctx` or a view from the implicit scope of `site`,
    /// Predef or an object imported in `ctx` may give class `q` member `name`; `None` if those are
    /// not all known.
    pub fn may_view_to(&mut self, (q, site): (SymbolId, TypeId), name: &str, ctx: Ctx) -> Option<bool> {
        let goal = Goal::Member(name);
        if self.extension_visible(name, ctx)
            || self
                .implicit_scope(site)
                .map_or(true, |s| s.into_iter().any(|c| self.may_view(c.sym, q, goal)))
        {
            return Some(true);
        }
        let mut objects = vec![self.resolve_full_name("scala.Predef$", true)?];
        self.imported_objects(ctx, &mut objects, true)?;
        for o in objects {
            for base in self.u.linearization(o) {
                for d in self.u.decls(base).ok()? {
                    if !self.u.symbol(d).flags.has(EXTENSION) && self.may_view(d, q, goal) {
                        return Some(true);
                    }
                }
            }
        }
        Some(false)
    }
}
