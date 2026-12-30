// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Polymorphic function types `[T] => List[T] => Option[T]` and the `apply` of polymorphic
//! functions (dotty's `typedPolyFunction`, `makePolyFunctionType`).

use super::Typer;
use super::poly_context_bounds::Fit;
use crate::ctx::{Ctx, Level};
use crate::tpd::{TNodeId, Tree as T};
use names::{name_kinds, nme};
use syntax::ast::flags as f;
use syntax::ast::{List, NodeId, TName, Tree};
use tasty::{Kind, NameId, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Polymorphic function type `id`: `PolyFunction { def apply[T](x$1: P): R }`, for
    /// `[T] => P ?=> R` with a `using` clause that starts with the evidence of context bounds
    /// (dotty's `makePolyFunctionType`, typed as a refined type); erased and by-name parameters
    /// are refused.
    pub fn typed_poly_function_type(&mut self, id: NodeId, targs: List, body: NodeId, ctx: Ctx) -> TNodeId {
        let body = self.normalized_poly_body(body);
        let Tree::Function { args, body: result, ref mods, .. } = *self.ast.tree(body) else {
            return self.unsupported(id, "polymorphic function type of another form");
        };
        let contextual = match mods {
            Some((m, erased)) => {
                let flags = self.ast.modifiers(*m).flags;
                if erased.contains(&true) || !matches!(flags, f::IMPURE | f::GIVEN) {
                    return self.unsupported(id, "polymorphic function type of another form");
                }
                flags == f::GIVEN
            }
            None => false,
        };
        let given = if contextual { f::GIVEN } else { f::EMPTY };
        let (targs, mut evidence) = self.poly_evidence(targs);
        if !evidence.is_empty() && !matches!(self.evidence_fit(&evidence, args), Fit::After) {
            return self.unsupported(id, "polymorphic function type with evidence among its parameters");
        }
        let joined = if contextual { std::mem::take(&mut evidence) } else { Vec::new() };
        let joined: Vec<NodeId> = joined.into_iter().map(|e| self.given_param(e)).collect();
        let first_written = joined.len();
        let class = self.refinement_class(ctx);
        let parent = self.u.class_ref(crate::defn::POLY_FUNCTION);
        self.u.set_parents(class, vec![parent]);
        let owner =
            self.syms.define(self.u, self.names, nme::APPLY, Kind::Def, class, f::METHOD.or(f::SYNTHETIC));
        let (tparams, lctx) = match self.poly_type_params(targs, owner, ctx) {
            Ok(entered) => entered,
            Err(refused) => return refused,
        };
        let lctx = Ctx { owner, ..lctx };
        let tparam_trees: Vec<TNodeId> =
            self.ast.items(targs).to_vec().into_iter().map(|p| self.typed_type_def(p, lctx)).collect();
        let (mut params, mut param_trees) = (Vec::new(), Vec::new());
        for (i, a) in joined.into_iter().chain(self.ast.items(args).to_vec()).enumerate() {
            let (name, tpt, flags) = match *self.ast.tree(a) {
                Tree::ValDef { name, tpt, .. } => (self.text(name.name).to_owned(), tpt, f::TERM_PARAM),
                _ => {
                    let name = name_kinds::synthetic_param(i + 1 - first_written);
                    (name, a, f::TERM_PARAM.or(f::SYNTHETIC))
                }
            };
            if matches!(self.ast.tree(tpt), Tree::ByNameTypeTree { .. }) {
                return self.unsupported(a, "polymorphic function type with a by-name parameter");
            }
            let typed = self.typed_type(tpt, lctx);
            if self.is_error(typed) {
                return typed;
            }
            let p = self.syms.define(
                self.u,
                self.names,
                &name,
                Kind::Param,
                owner,
                flags.or(given).to_term_flags(),
            );
            let tpe = self.tpd.tpe(typed);
            self.u.set_info(p, tpe);
            self.levels.enter(lctx.level, &name, p);
            params.push(p);
            let span = if a == tpt { self.tpd.span(typed).to_synthetic() } else { self.ast.span(a) };
            param_trees.push(self.build().val_def(p, typed, None, span));
        }
        let result_tree = self.typed_type(result, lctx);
        if self.is_error(result_tree) {
            return result_tree;
        }
        let result_tree = match self.evidence_function_tree(&evidence, result_tree, lctx) {
            Ok(tree) => tree,
            Err(refused) => return refused,
        };
        let result = self.tpd.tpe(result_tree);
        let binder = self.syms.fresh_binder();
        let names: Vec<(NameId, TypeId)> =
            params.iter().map(|&p| (self.u.interned_name(p), self.u.info(p))).collect();
        let result = self.param_refs(result, &params, binder);
        let method = self.u.intern_method(binder, &names, result, contextual, contextual);
        let tpe = self.poly_function_of(&tparams, method);
        let Type::Refined(parent, _, info) = *self.u.ty(tpe) else { unreachable!("a refined type") };
        self.u.set_info(owner, info);
        let first = tparam_trees.first().map_or(self.tpd.span(result_tree), |&t| self.tpd.span(t));
        let def_span = first.union(self.tpd.span(result_tree)).to_synthetic();
        let apply = self.build().def_def(owner, &[&tparam_trees, &param_trees], result_tree, None, def_span);
        let tpt = self.type_tree(parent, def_span.start_pos(), false);
        let refinements = self.tpd.list(&[apply]);
        self.tpd.node(T::RefinedTypeTree { tpt, refinements }, self.ast.span(id), Some(tpe), None)
    }

    /// `qual.apply` of a polymorphic function `qual` of type `pre`, typed by the refinement;
    /// `None` for other selections.
    pub fn poly_function_select(
        &mut self,
        id: NodeId,
        qual: TNodeId,
        pre: TypeId,
        name: TName,
    ) -> Option<TNodeId> {
        if name.is_type || self.text(name.name) != nme::APPLY {
            return None;
        }
        self.poly_apply(qual, pre, self.ast.span(id))
    }

    /// The info of `pre.apply` referred to by `fun_tpe` if `pre` is of a polymorphic function type.
    pub fn poly_apply_info(&mut self, fun_tpe: TypeId) -> Option<TypeId> {
        let (pre, name) = self.u.term_ref(fun_tpe)?;
        if self.u.name(name) != nme::APPLY {
            return None;
        }
        self.u.poly_function_apply_of(pre)
    }

    /// `qual.apply` at `span` if `qual`'s type `pre` is a polymorphic function type.
    pub fn poly_apply(&mut self, qual: TNodeId, pre: TypeId, span: syntax::ast::Span) -> Option<TNodeId> {
        self.u.poly_function_apply_of(pre)?;
        let apply = self.u.intern_name(nme::APPLY);
        let tpe = self.u.intern_type(Type::TermRef(pre, apply));
        let name = TName { name: self.name(nme::APPLY), is_type: false };
        Some(self.tpd.node(T::Select { qualifier: qual, name }, span, Some(tpe), None))
    }

    /// `PolyFunction { def apply: [tparams]method }`, `method` referring to `tparams` by symbol.
    pub fn poly_function_of(&mut self, tparams: &[SymbolId], method: TypeId) -> TypeId {
        let binder = self.syms.fresh_binder();
        let params: Vec<(NameId, TypeId)> = tparams
            .iter()
            .map(|&p| {
                let bounds = self.u.info(p);
                (self.u.interned_name(p), self.param_refs(bounds, tparams, binder))
            })
            .collect();
        let result = self.param_refs(method, tparams, binder);
        let info = self.u.intern_poly(binder, &params, result);
        let parent = self.u.class_ref(crate::defn::POLY_FUNCTION);
        let apply = self.u.intern_name(nme::APPLY);
        self.u.intern_type(Type::Refined(parent, apply, info))
    }

    /// Type parameters `targs` of a polymorphic function owned by `owner`, entered in a scope of
    /// their own, with their bounds; the context of that scope.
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

    /// A synthetic method outside its owner's declarations, the owner of the parameters of a
    /// polymorphic function until its closure method exists.
    pub fn poly_apply_owner(&mut self, ctx: Ctx) -> SymbolId {
        let owner = self.syms.define(
            self.u,
            self.names,
            nme::APPLY,
            Kind::Def,
            ctx.owner,
            f::METHOD.or(f::SYNTHETIC),
        );
        self.u.unenter(owner);
        self.gadt.poly_owners.entry(ctx.owner).or_default().push(owner);
        owner
    }

    /// `body` without enclosing parentheses or empty blocks (dotty's `normalizePolyFunction`).
    pub fn normalized_poly_body(&self, mut body: NodeId) -> NodeId {
        loop {
            match *self.ast.tree(body) {
                Tree::Parens { t } => body = t,
                Tree::Block { stats, expr: Some(e) } if self.ast.items(stats).is_empty() => body = e,
                _ => return body,
            }
        }
    }
}
