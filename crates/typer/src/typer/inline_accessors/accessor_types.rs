// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/AccessProxies.scala
//   compiler/src/dotty/tools/dotc/inlines/PrepareInlineable.scala
//! The parameter, result and type argument trees of inline accessors.

use super::super::Typer;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tpd, Tree as T};
use syntax::ast::flags::{self as f, FlagSet};
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::{Binder, NameId, SymbolId, Type, TypeId, Universe};

/// A parameter clause of an accessed method: its binder, parameters and their flags.
pub struct Clause {
    pub binder: Option<Binder>,
    pub params: Vec<(NameId, TypeId)>,
    /// The symbols of the parameters of a source method's value clause, which later clauses and
    /// the result refer to.
    pub syms: Vec<SymbolId>,
    pub flags: FlagSet,
}

/// A parameter of an accessed method that a type of its accessor refers to.
pub struct ParamName {
    reference: TypeId,
    name: String,
    is_type: bool,
}

/// Makes the parameter and result type trees of typed accessor definition `def` and the type
/// arguments of its forwarding call type trees of their types, and passes its repeated
/// parameters on as they are, `f(xs)` for `f(xs*)` (dotty's `tpd.DefDef`, `appliedToArgss`).
pub fn with_type_trees(tpd: &mut Tpd, def: TNodeId) {
    let T::DefDef { paramss, tpt, rhs, .. } = *tpd.tree(def) else { return };
    let mut tpts = vec![tpt];
    for &clause in tpd.clause_items(paramss) {
        for &p in tpd.items(clause) {
            match *tpd.tree(p) {
                T::ValDef { tpt, .. } => tpts.push(tpt),
                T::TypeDef { rhs, .. } => tpts.push(rhs),
                _ => {}
            }
        }
    }
    let mut call = rhs;
    while let Some(c) = call {
        call = match *tpd.tree(c) {
            T::Apply { fun, args } => {
                for a in tpd.items(args).to_vec() {
                    if let T::Typed { expr, .. } = *tpd.tree(a)
                        && tpd.span(a).is_synthetic()
                    {
                        let e = tpd.get(expr);
                        let (tree, tpe, sym) = (e.tree.clone(), e.tpe, e.sym);
                        let node = tpd.get_mut(a);
                        (node.tree, node.tpe, node.sym) = (tree, tpe, sym);
                    }
                }
                Some(fun)
            }
            T::Assign { lhs: fun, .. } => Some(fun),
            T::TypeApply { fun, args } => {
                tpts.extend_from_slice(tpd.items(args));
                Some(fun)
            }
            _ => None,
        };
    }
    for c in tpts {
        let node = tpd.get_mut(c);
        (node.tree, node.sym) = (T::TypeTree { inferred: false }, None);
    }
}

impl Typer<'_> {
    /// Makes the type tree of `tpe` in an accessor whose parameter clauses so far are `clauses`,
    /// its references to their parameters replaced once the tree is typed (`accessor_tpt_typed`).
    pub fn accessor_tpt(&mut self, tpe: TypeId, clauses: &[Clause]) -> NodeId {
        let tpt = self.splice_type(tpe);
        let mut params = Vec::new();
        for clause in clauses {
            let is_type = clause.flags.is(f::TYPE_PARAM);
            for (i, &(name, _)) in clause.params.iter().enumerate() {
                let by_symbol = clause.syms.get(i).map(|&s| Type::Sym(None, s));
                let by_binder = clause.binder.map(|b| Type::Param(b, i as u32));
                for reference in by_symbol.into_iter().chain(by_binder) {
                    let reference = self.u.intern_type(reference);
                    if self.u.any_part(tpe, &mut |_, part| part == reference) {
                        let name = self.u.name(name).to_owned();
                        params.push(ParamName { reference, name, is_type });
                    }
                }
            }
        }
        if !params.is_empty() {
            self.accessors.param_types.insert(tpt, params);
        }
        tpt
    }

    /// Replaces in the type of `typed`, which `tpt` stands for, the parameters of the accessed
    /// method by those of the accessor being typed in `ctx`, if `accessor_tpt` made `tpt`.
    pub fn accessor_tpt_typed(&mut self, tpt: NodeId, typed: TNodeId, ctx: Ctx) {
        let Some(params) = self.accessors.param_types.remove(&tpt) else { return };
        let refs: Vec<_> = params
            .iter()
            .filter_map(|p| {
                let found = self.find_ref(&p.name, p.is_type, ctx).ok().flatten()?;
                Some(self.u.intern_type(Type::Sym(None, *found.syms.first()?)))
            })
            .collect();
        if refs.len() != params.len() {
            self.unsupported_at(self.ast.span(tpt), "inline accessor without its parameters in scope");
            return;
        }

        let tpe = self.tpd.tpe(typed);
        let tpe = self.u.map_type_and_kept_sets(tpe, &mut |_, x| {
            params.iter().position(|p| p.reference == x).map(|i| refs[i])
        });
        self.tpd.get_mut(typed).tpe = Some(tpe);
    }
}

/// Makes the type tree of `tpe` in an accessor with type parameters named as `locals`: each of
/// them by name, applied types of them part by part, else `tpe` spliced; `None`, reported at
/// `span`, for another type referring to them.
pub fn passing_tpt(t: &mut Typer<'_>, tpe: TypeId, locals: &[SymbolId], span: Span) -> Option<NodeId> {
    if !refers_to_locals(t.u, tpe, locals) {
        return Some(t.splice_type(tpe));
    }
    match *t.u.ty(tpe) {
        Type::Sym(_, s) if locals.contains(&s) => {
            let name = TName { name: t.name(&t.u.symbol(s).name.clone()), is_type: true };
            Some(t.ast.node(Tree::Ident { name }))
        }
        Type::Applied(tycon, args) => {
            let tpt = passing_tpt(t, tycon, locals, span)?;
            let args = (0..t.u.types_of(args).len())
                .map(|i| {
                    let a = t.u.types_of(args)[i];
                    passing_tpt(t, a, locals, span)
                })
                .collect::<Option<Vec<_>>>()?;
            let args = t.ast.list(&args);
            Some(t.ast.node(Tree::AppliedTypeTree { tpt, args }))
        }
        Type::Bounds(lo, hi) => {
            let lo = Some(passing_tpt(t, lo, locals, span)?);
            let hi = Some(passing_tpt(t, hi, locals, span)?);
            Some(t.ast.node(Tree::TypeBoundsTree { lo, hi, alias: None }))
        }
        _ => {
            t.unsupported_at(span, "inline accessor of a type built of the inline method's types");
            None
        }
    }
}

/// Whether `tpe` refers to one of `locals`.
fn refers_to_locals(u: &Universe, tpe: TypeId, locals: &[SymbolId]) -> bool {
    u.any_part(tpe, &mut |u, p| u.sym_of(p).is_some_and(|s| locals.contains(&s)))
}
