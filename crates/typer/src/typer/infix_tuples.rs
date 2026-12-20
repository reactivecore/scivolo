// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Tuple arguments of infix operations, `a op (b, c)`, passed as separate arguments unless every
//! alternative of `op` is unary, and several arguments of a unary method passed as one tuple
//! (dotty's `needsTupledDual`, `tupledDual`).

use super::{Refusal, Typer};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{Attrs, NodeId, Span, TName, Tree};
use syntax::config::Features;
use tasty::{NameId, SymbolId, TypeId};

impl Typer<'_> {
    /// Replaces the arguments of `proto`, more than one, by their tuple when `params`, those of
    /// the applied clause, are one that is not repeated, unless `noAutoTupling` is enabled.
    pub fn tuple_args_of_unary(
        &mut self,
        proto: usize,
        params: &[(NameId, TypeId)],
        ctx: Ctx,
    ) -> Result<(), Refusal> {
        let &[(_, p)] = params else { return Ok(()) };
        self.tuple_args(proto, p, ctx)
    }

    /// Replaces the arguments of `proto`, more than one, by their tuple when every one of `alts`
    /// is unary (dotty's `adapt` of an overloaded reference with `needsTupledDual`), unless
    /// `noAutoTupling` is enabled.
    pub fn tuple_args_of_unary_alternatives(
        &mut self,
        proto: usize,
        alts: &[SymbolId],
        ctx: Ctx,
    ) -> Result<(), Refusal> {
        if alts.is_empty() || !alts.iter().all(|&s| self.is_unary(s)) {
            return Ok(());
        }
        let info = self.u.info(alts[0]);
        let Some((_, params)) = self.u.param_clauses(info).into_iter().next() else { return Ok(()) };
        self.tuple_args(proto, params[0], ctx)
    }

    /// Replaces the arguments of `proto`, more than one, by their tuple when parameter `p` of
    /// the applied clause is not repeated, unless `noAutoTupling` is enabled.
    fn tuple_args(&mut self, proto: usize, p: TypeId, ctx: Ctx) -> Result<(), Refusal> {
        let args = self.protos[proto].args.clone();
        if args.len() < 2 || self.repeated_param_elem(p).is_some() {
            return Ok(());
        }
        if self.feature_enabled(Features::NO_AUTO_TUPLING, names::nme::NO_AUTO_TUPLING, ctx) {
            return Ok(());
        }
        if self.protos[proto].typed.is_some() {
            return Err(Refusal::gap("auto-tupled arguments typed before tupling"));
        }
        let written = |t: &Self, a: NodeId| t.ast.parens_span(a).unwrap_or_else(|| t.ast.span(a));
        let (first, last) = (written(self, args[0]), written(self, args[args.len() - 1]));
        let span = Span::synthetic(first.start(), last.end());
        let trees = self.ast.list(&args);
        let named = args.iter().any(|&a| matches!(self.ast.tree(a), Tree::NamedArg { .. }));
        let tuple = if named || args.len() > super::small_tuples::MAX_TUPLE_ARITY {
            self.ast.node(Tree::Tuple { trees })
        } else {
            let module = TName { name: self.name(&format!("scala.Tuple{}", args.len())), is_type: false };
            let fun = self.ast.node(Tree::TypedSplice { sym: module });
            self.ast.with_span(fun, Span::synthetic(first.start(), first.start()));
            self.ast.node(Tree::Apply { fun, args: trees })
        };
        self.ast.with_span(tuple, span);
        self.protos[proto].args = vec![tuple];
        Ok(())
    }

    /// The elements of the tuple argument of infix application `id`, if it has more than one.
    pub fn infix_tuple_elems(&self, id: NodeId, args: &[NodeId]) -> Option<Vec<NodeId>> {
        if !self.ast.attrs(id).contains(Attrs::INFIX_TUPLE_APPLY) {
            return None;
        }
        let [arg] = *args else { return None };
        let (Tree::Tuple { trees } | Tree::Apply { args: trees, .. }) = *self.ast.tree(arg) else {
            return None;
        };
        Some(self.ast.items(trees).to_vec()).filter(|elems| elems.len() > 1)
    }

    /// Replaces the arguments of `proto` by its tupled dual when not every one of `alts` is unary.
    pub fn untuple_unless_unary(&mut self, proto: usize, alts: &[SymbolId]) -> Result<(), Refusal> {
        match self.untupled_args(proto, alts) {
            Some(elems) => self.untuple(proto, elems),
            None => Ok(()),
        }
    }

    /// Replaces the arguments of `proto` by its tupled dual when the clause of function `fun` they
    /// are applied to is not unary, as `(": ", "b")` in ``"a" `prefix` (": ", "b")`` of
    /// `extension (s: String) def prefix(sep: String, other: String)`.
    pub fn untuple_unless_unary_clause(&mut self, proto: usize, fun: TNodeId) -> Result<(), Refusal> {
        let Some(elems) = self.protos[proto].dual.clone() else { return Ok(()) };
        let tpe = self.tpd.tpe(fun);
        let mut info = self.method_info(tpe).unwrap_or(tpe);
        while let Some(m) = self.u.method(self.u.strip_poly(info))
            && m.contextual
            && !self.protos[proto].using
        {
            info = m.result;
        }
        let clause = self.u.param_clauses(info).into_iter().next();
        if matches!(clause, Some((_, ps)) if self.is_unary_clause(&ps)) {
            return Ok(());
        }
        self.untuple(proto, elems)
    }

    /// Replaces the arguments of `proto` by `elems`, the elements of its tuple.
    fn untuple(&mut self, proto: usize, elems: Vec<NodeId>) -> Result<(), Refusal> {
        if self.protos[proto].typed.is_some() {
            return Err(Refusal::gap("infix tuple argument typed before untupling"));
        }
        let p = &mut self.protos[proto];
        p.args = elems;
        p.dual = None;
        Ok(())
    }

    /// The tupled dual of the arguments of `proto` if not every one of `alts` is unary.
    pub fn untupled_args(&mut self, proto: usize, alts: &[SymbolId]) -> Option<Vec<NodeId>> {
        let elems = self.protos[proto].dual.clone()?;
        (!alts.iter().all(|&s| self.is_unary(s))).then_some(elems)
    }

    /// Whether the first parameter clause of `s` has exactly one parameter, not repeated
    /// (dotty's `isUnary`).
    pub fn is_unary(&mut self, s: SymbolId) -> bool {
        self.complete(s);
        let info = self.u.info(s);
        let clause = self.u.param_clauses(info).into_iter().next();
        clause.is_some_and(|(_, ps)| self.is_unary_clause(&ps))
    }

    /// Whether a clause of parameter types `ps` has exactly one parameter, not repeated.
    fn is_unary_clause(&mut self, ps: &[TypeId]) -> bool {
        matches!(*ps, [p] if self.repeated_param_elem(p).is_none())
    }
}
