// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Dynamic.scala
//! Calls of structural methods, applied like methods and then rewritten to `applyDynamic`
//! (dotty's `handleStructural` for method types).

use super::implicits::has_stable_erasure;
use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::{Binder, NameId, Type, TypeId};

/// A parameter clause of a structural method: its binder and its parameters.
type StructuralClause = (Binder, Vec<(NameId, TypeId)>);

impl Typer<'_> {
    /// `qual.name` for structural method `name` of type `method`: a selection without a symbol
    /// that `structural_call` rewrites once it is applied.
    pub fn structural_method(&mut self, qual: TNodeId, name: TName, method: TypeId, span: Span) -> TNodeId {
        let select = self.tpd.node(T::Select { qualifier: qual, name }, span, Some(method), None);
        self.dynamic.structural.insert(select);
        select
    }

    /// `tree` if it is no fully applied structural method; else
    /// `qual.applyDynamic("name", classOf[P1], …)(args…)` cast to its type, the arguments of all
    /// its clauses flattened (dotty's `handleStructural`).
    pub fn structural_call(&mut self, tree: TNodeId, ctx: Ctx) -> TNodeId {
        if self.dynamic.structural.is_empty() {
            return tree;
        }
        let Some(tpe) = self.tpd.get(tree).tpe else { return tree };
        if matches!(self.u.ty(tpe), Type::Method { .. } | Type::Poly { .. }) {
            return tree;
        }
        let (mut f, mut clauses) = (tree, Vec::new());
        while let T::Apply { fun, args } = *self.tpd.tree(f) {
            clauses.push(self.tpd.items(args).to_vec());
            f = fun;
        }
        if !self.dynamic.structural.remove(&f) {
            return tree;
        }
        let T::Select { qualifier: qual, name } = *self.tpd.tree(f) else { return tree };
        let span = self.tpd.span(tree);
        let params = match self.structural_params(self.tpd.tpe(f), (name, span), true, ctx) {
            Ok(params) => params,
            Err(error) => return error,
        };
        clauses.reverse();
        let args: Vec<TNodeId> = clauses.concat();
        if args.len() != params.len() {
            return self.unsupported_tree(span, "structural call with lifted or missing arguments");
        }
        let selectable = match self.selectable_qual(qual, ctx) {
            Ok(q) => q,
            Err(what) => return self.unsupported_tree(span, what),
        };
        let qual_tpe = self.zonk(self.tpd.tpe(selectable));
        let with_classes = self.takes_class_ofs(qual_tpe);
        if with_classes && !params.iter().all(|&p| has_stable_erasure(self, p)) {
            return self.structural_error(name, span, "has a parameter type with an unstable erasure");
        }
        let class_ofs = match with_classes {
            true => self.class_ofs(f, &params),
            false => Some(Vec::new()),
        };
        let Some(class_ofs) = class_ofs else {
            return self.unsupported_tree(span, "structural parameter of an array, value class or no class");
        };
        let text = self.text(name.name).to_owned();
        let (fun, literal) = self.structural_fun(selectable, nme::APPLY_DYNAMIC, &text, self.tpd.span(f));
        let first: Vec<NodeId> = std::iter::once(literal).chain(class_ofs).collect();
        let (inner, _) = self.applied(fun, &first);
        let spliced: Vec<NodeId> = args.into_iter().map(|a| self.spliced(a)).collect();
        let (outer, _) = self.applied(inner, &spliced);
        let call = self.typed(outer, Pt::Any, ctx);
        if with_classes {
            self.written_class_ofs(call);
        }
        self.structural_cast(span, (qual, call), tpe, ctx)
    }

    /// Flattens the parameter types of all clauses of structural method `name` of type `method`
    /// called at `span`; an error tree if a parameter is repeated, or if a parameter or, with
    /// `result`, the result refers to a parameter, as `def get(x: String): x.type`, but not
    /// through an alias, as `def get(y: C): y.S` of `class C { type S = String }` (dotty's
    /// `isDependentMethod`).
    pub fn structural_params(
        &mut self,
        mut method: TypeId,
        (name, span): (TName, Span),
        result: bool,
        ctx: Ctx,
    ) -> Result<Vec<TypeId>, TNodeId> {
        let (mut params, mut clauses) = (Vec::new(), Vec::new());
        while let Some((binder, ps, result)) =
            self.u.method(method).map(|m| (m.binder, m.params.to_vec(), m.result))
        {
            clauses.push((binder, ps.clone()));
            for &(_, p) in &ps {
                if self.repeated_elem(p).is_some() {
                    return Err(self.unsupported_tree(span, "structural method of repeated parameters"));
                }
                let Some(p) = self.without_deps(p, &clauses, ctx) else {
                    return Err(self.dependent_structural(name, span));
                };
                params.push(p);
            }
            method = result;
        }

        if result && self.without_deps(method, &clauses, ctx).is_none() {
            return Err(self.dependent_structural(name, span));
        }
        Ok(params)
    }

    /// Dealiases the references of `t` to the parameters of `clauses`, as `y.S` to `String`;
    /// `None` if one remains (dotty's `TrueDeps`).
    fn without_deps(&mut self, mut t: TypeId, clauses: &[StructuralClause], ctx: Ctx) -> Option<TypeId> {
        let owner = self.param_owner(t, ctx.owner);
        for (binder, ps) in clauses {
            t = self.without_false_deps(t, (*binder, ps), owner);
            if self.mentions_params(t, *binder, owner) {
                return None;
            }
        }
        Some(t)
    }

    /// Reports structural method `name` called at `span` as one whose parameters or result
    /// depend on its parameters, and returns an error tree.
    fn dependent_structural(&mut self, name: TName, span: Span) -> TNodeId {
        self.structural_error(name, span, "has a method type with inter-parameter dependencies")
    }

    /// Reports structural method `name` called at `span` as not allowed for `reason`, as
    /// `def put(x: T): Int` of a type parameter `T` or `def get(x: String): x.type`, and returns
    /// an error tree.
    fn structural_error(&mut self, name: TName, span: Span, reason: &str) -> TNodeId {
        let text = self.text(name.name);
        self.error_at(span, format!("Structural access not allowed on method {text} because it {reason}"));
        self.error_tree(span)
    }

    /// The method owning a parameter `t` refers to, if any, but a method enclosing `site`, as `f`
    /// of `t` in `t.A` of `def f[T <: AnyRef { type A; def id(x: A): A }](t: T) = t.id(…)`.
    fn param_owner(&mut self, t: TypeId, site: tasty::SymbolId) -> Option<tasty::SymbolId> {
        let mut owner = None;
        self.u.map_type(t, &mut |u, part| {
            if let Some(s) = u.sym_of(part)
                && u.symbol(s).kind == tasty::Kind::Param
                && let Some(o) = u.symbol(s).owner
                && !crate::sealed::is_contained_in(u, site, o)
            {
                owner = owner.or(Some(o));
            }
            None
        });
        owner
    }

    /// Refuses the structural methods no application rewrote.
    pub fn check_structural_calls(&mut self) {
        let spans: Vec<Span> = self.dynamic.structural.iter().map(|&s| self.tpd.span(s)).collect();
        if let Some(&span) = spans.iter().min_by_key(|s| (s.start(), s.end())) {
            self.unsupported_at(span, "structural method applied through another tree");
        }
    }

    /// The untyped `qual.selector` at `span` and the literal `"name"` after it (dotty's
    /// `structuralCall`).
    pub fn structural_fun(
        &mut self,
        qual: TNodeId,
        selector: &str,
        name: &str,
        span: Span,
    ) -> (NodeId, NodeId) {
        let qualifier = self.spliced(qual);
        let selector = TName { name: self.name(selector), is_type: false };
        let fun = self.ast.node(Tree::Select { qualifier, name: selector });
        self.ast.with_span(fun, span);
        (fun, self.string_literal(&tasty::encode(name), span.end_pos()))
    }
}
