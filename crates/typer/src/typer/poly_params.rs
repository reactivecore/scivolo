// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The type parameters and parameters of polymorphic functions and their types.

use super::Typer;
use super::poly_context_bounds::Evidence;
use crate::ctx::{Ctx, Level};
use crate::tpd::TNodeId;
use names::name_kinds;
use syntax::ast::flags as f;
use syntax::ast::{List, NodeId, Tree};
use tasty::{Kind, SymbolId, Type};

/// The parameters of a polymorphic function type.
pub struct PolyParams {
    /// Their symbols.
    pub syms: Vec<SymbolId>,
    /// Their definitions.
    pub trees: Vec<TNodeId>,
}

impl Typer<'_> {
    /// Enters type parameters `targs` of a polymorphic function owned by `owner` in a scope of
    /// their own, with their bounds, and gives them with the context of that scope.
    pub fn poly_type_params(
        &mut self,
        targs: List,
        owner: SymbolId,
        ctx: Ctx,
    ) -> Result<(Vec<SymbolId>, Ctx), TNodeId> {
        let level = self.levels.push(Some(ctx.level), Level::Scope(Vec::new()));
        let lctx = Ctx { level, ..ctx };
        let params = self.ast.items(targs).to_vec();
        let mut syms = Vec::new();
        for &p in &params {
            let Tree::TypeDef { name, mods, rhs } = *self.ast.tree(p) else {
                return Err(self.unsupported(p, "polymorphic function type parameter"));
            };
            if matches!(self.ast.tree(rhs), Tree::ContextBounds { .. }) {
                return Err(self.unsupported(p, "polymorphic function with a context bound"));
            }
            let text = self.text(name.name).to_owned();
            let flags = self.ast.modifiers(mods).flags.or(f::TYPE_PARAM).to_type_flags();
            let s = self.syms.define(self.u, self.names, &text, Kind::TypeParam, owner, flags);
            self.syms.by_tree.insert(p, s);
            self.levels.enter(level, &text, s);
            syms.push(s);
        }
        for (&p, &s) in params.iter().zip(&syms) {
            let Tree::TypeDef { rhs, .. } = *self.ast.tree(p) else { continue };
            let info = self.type_def_info(rhs, lctx.with_owner(s));
            if matches!(self.u.ty(info), Type::Error) {
                return Err(self.error_tree(self.ast.span(p)));
            }
            self.u.set_info(s, info);
        }
        Ok((syms, lctx))
    }

    /// Types parameters `args` of a polymorphic function type in the scope of `ctx`, whose owner is
    /// its `apply`: `P` as `x$1: P`; `using` ones after those of `evidence` if `contextual`. Gives
    /// the tree of a refusal for a by-name parameter.
    pub fn poly_params(
        &mut self,
        args: List,
        evidence: Vec<Evidence>,
        contextual: bool,
        ctx: Ctx,
    ) -> Result<PolyParams, TNodeId> {
        let given = if contextual { f::GIVEN } else { f::EMPTY };
        let evidence: Vec<NodeId> = evidence.into_iter().map(|e| self.given_param(e)).collect();
        let first_written = evidence.len();
        let mut params = PolyParams { syms: Vec::new(), trees: Vec::new() };
        for (i, a) in evidence.into_iter().chain(self.ast.items(args).to_vec()).enumerate() {
            let (name, tpt, flags) = match *self.ast.tree(a) {
                Tree::ValDef { name, tpt, .. } => (self.text(name.name).to_owned(), tpt, f::TERM_PARAM),
                _ => {
                    let name = name_kinds::synthetic_param(i + 1 - first_written);
                    (name, a, f::TERM_PARAM.or(f::SYNTHETIC))
                }
            };
            if matches!(self.ast.tree(tpt), Tree::ByNameTypeTree { .. }) {
                return Err(self.unsupported(a, "polymorphic function type with a by-name parameter"));
            }
            let typed = self.typed_type(tpt, ctx);
            if self.is_error(typed) {
                return Err(typed);
            }

            let flags = flags.or(given).to_term_flags();
            let p = self.syms.define(self.u, self.names, &name, Kind::Param, ctx.owner, flags);
            let tpe = self.tpd.tpe(typed);
            self.u.set_info(p, tpe);
            self.levels.enter(ctx.level, &name, p);
            params.syms.push(p);
            let span = if a == tpt { self.tpd.span(typed).to_synthetic() } else { self.ast.span(a) };
            params.trees.push(self.build().val_def(p, typed, None, span));
        }
        Ok(params)
    }
}
