//! Implicit arguments that no implicit can supply in the code of `typeChecks`.

use super::Typer;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{Ast, NodeId, Tree};
use tasty::tags::{EXTENSION, GIVEN, IMPLICIT};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Whether no implicit can have type `formal`, searched in the code of `typeChecks` in `ctx`
    /// for method `meth` applied in `tree`, not an implicit, an extension method only where no
    /// view may give its receiver its name: a fully defined class type of the unit, not a
    /// function, in a unit that derives no instance, where each implicit of the unit but its
    /// parameters, of `ctx` and of the implicit scope of `formal` is of a class not deriving from
    /// it or of another monomorphic type.
    pub fn unsupplied_in_checked_code(
        &mut self,
        formal: TypeId,
        (meth, tree): (Option<SymbolId>, TNodeId),
        ctx: Ctx,
    ) -> bool {
        let Some((root, _)) = self.checked_code else { return false };
        let Some(m) = meth else { return false };
        let flags = self.u.symbol(m).flags;
        if [GIVEN, IMPLICIT].into_iter().any(|f| flags.has(f))
            || flags.has(EXTENSION) && !self.unviewed_receiver(tree, m, ctx)
            || self.u.by_name(formal).is_some()
            || !self.is_fully_defined(formal)
        {
            return false;
        }
        let Some(c) = self.types().direct_class(formal) else { return false };
        if !self.syms.flags.contains_key(&c) || self.u.is_module_class(c) {
            return false;
        }
        let function = self.u.linearization(c).into_iter().any(|b| {
            let name = self.u.full_name(b);
            name.starts_with("scala.Function") || name.starts_with("scala.ContextFunction")
        });
        let derives = |ast: &Ast, n: NodeId| matches!(ast.tree(n), Tree::Template { derived: Some(_), .. });
        if function || self.ast.exists_subtree(self.unit, &derives) || self.ast.exists_subtree(root, &derives)
        {
            return false;
        }
        let mut implicits: Vec<SymbolId> = (self.syms.flags.keys().copied())
            .filter(|&s| {
                let sym = self.u.symbol(s);
                sym.kind.is_term()
                    && sym.kind != Kind::Param
                    && (sym.flags.has(IMPLICIT) || sym.flags.has(GIVEN))
            })
            .collect();
        let (Ok(visible), Ok(scope)) =
            (self.contextual_implicits(ctx, &mut |_, _| true), self.implicit_scope(formal))
        else {
            return false;
        };
        implicits.extend(visible.into_iter().flatten().chain(scope).map(|c| c.sym));
        implicits.into_iter().all(|s| self.cannot_supply(s, c, formal))
    }

    /// Whether extension method `m`, applied in `tree` to its receiver, is a call that no implicit
    /// view or extension method of the implicit scope may replace for the receiver's type.
    fn unviewed_receiver(&mut self, tree: TNodeId, m: SymbolId, ctx: Ctx) -> bool {
        let T::Apply { args, .. } = *self.tpd.tree(tree) else { return false };
        let [receiver] = self.tpd.items(args)[..] else { return false };
        let tpe = self.tpd.tpe(receiver);
        let Some((q, site)) = self.member_site(tpe) else { return false };
        let name = self.u.symbol(m).name.clone();
        !self.may_view_member(q, site, &name, ctx)
    }

    /// Whether implicit `s` is of a class not deriving from `c`, or of a monomorphic type other
    /// than `formal`.
    fn cannot_supply(&mut self, s: SymbolId, c: SymbolId, formal: TypeId) -> bool {
        let (mut t, mut poly) = (self.u.info(s), false);
        loop {
            t = match *self.u.ty(t) {
                Type::Poly { result, .. } => {
                    poly = true;
                    result
                }
                Type::Method { result, .. } => result,
                _ => break,
            };
        }
        let t = self.u.widen(t);
        let t = self.u.dealias(t);
        let Some(class) = self.types().direct_class(t) else { return false };
        !self.u.derives_from(class, c) || !poly && self.is_fully_defined(t) && !self.u.is_subtype(t, formal)
    }
}
