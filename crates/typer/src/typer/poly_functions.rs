// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Polymorphic function types `[T] => List[T] => Option[T]` and the `apply` of polymorphic
//! functions (dotty's `typedPolyFunction`, `makePolyFunctionType`).

use super::Typer;
use super::poly_context_bounds::Fit;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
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
        let (targs, mut evidence) = self.poly_evidence(targs);
        if !evidence.is_empty() && !matches!(self.evidence_fit(&evidence, args), Fit::After) {
            return self.unsupported(id, "polymorphic function type with evidence among its parameters");
        }
        let joined = if contextual { std::mem::take(&mut evidence) } else { Vec::new() };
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
        let params = match self.poly_params(args, joined, contextual, lctx) {
            Ok(params) => params,
            Err(refused) => return refused,
        };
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
            params.syms.iter().map(|&p| (self.u.interned_name(p), self.u.info(p))).collect();
        let result = self.param_refs(result, &params.syms, binder);
        let method = self.u.intern_method(binder, &names, result, contextual, contextual);
        let tpe = self.poly_function_of(&tparams, method);
        let Type::Refined(parent, _, info) = *self.u.ty(tpe) else { unreachable!("a refined type") };
        self.u.set_info(owner, info);
        let first = tparam_trees.first().map_or(self.tpd.span(result_tree), |&t| self.tpd.span(t));
        let def_span = first.union(self.tpd.span(result_tree)).to_synthetic();
        let apply = self.build().def_def(owner, &[&tparam_trees, &params.trees], result_tree, None, def_span);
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
