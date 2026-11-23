// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/AccessProxies.scala
//   compiler/src/dotty/tools/dotc/inlines/PrepareInlineable.scala
//! The parameter, result and type argument trees of inline accessors.

use super::super::Typer;
use crate::tpd::{TNodeId, Tpd, Tree as T};
use syntax::ast::flags::{self as f, FlagSet};
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::{Binder, NameId, SymbolId, Type, TypeId, Universe};

/// A parameter clause of an accessed method: its binder, parameters and their flags.
pub struct Clause {
    pub binder: Option<Binder>,
    pub params: Vec<(NameId, TypeId)>,
    pub flags: FlagSet,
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

/// Makes the type tree of `tpe` in an accessor whose parameter clauses so far are `clauses`:
/// `tpe` spliced, with its references to their parameters by name; `None`, reported at `span`,
/// for a type it cannot rebuild around them, as a refinement over a parameter.
pub fn accessor_tpt(t: &mut Typer<'_>, tpe: TypeId, clauses: &[Clause], span: Span) -> Option<NodeId> {
    if !refers_to_params(t.u, tpe, clauses) {
        return Some(t.splice_type(tpe));
    }
    let tree = match *t.u.ty(tpe) {
        Type::Param(..) => {
            let (name, reference) = param_ref(t, tpe, clauses)?;
            return Some(match name.is_type {
                true => reference,
                false => t.ast.node(Tree::SingletonTypeTree { reference }),
            });
        }
        Type::Applied(tycon, args) => {
            let tpt = accessor_tpt(t, tycon, clauses, span)?;
            let args = (0..t.u.types_of(args).len())
                .map(|i| {
                    let a = t.u.types_of(args)[i];
                    accessor_tpt(t, a, clauses, span)
                })
                .collect::<Option<Vec<_>>>()?;
            let args = t.ast.list(&args);
            Tree::AppliedTypeTree { tpt, args }
        }
        Type::Sym(Some(p), s) if t.u.is_type_symbol(s) => {
            let qualifier = path(t, p, clauses, span)?;
            let name = TName { name: t.name(&t.u.symbol(s).name.clone()), is_type: true };
            Tree::Select { qualifier, name }
        }
        Type::TypeRef(p, n) => {
            let qualifier = path(t, p, clauses, span)?;
            let n = t.u.name(n).to_owned();
            Tree::Select { qualifier, name: TName { name: t.name(&n), is_type: true } }
        }
        Type::Sym(Some(_), _) | Type::TermRef(..) => {
            let reference = path(t, tpe, clauses, span)?;
            Tree::SingletonTypeTree { reference }
        }
        Type::Bounds(lo, hi) => {
            let lo = Some(accessor_tpt(t, lo, clauses, span)?);
            let hi = Some(accessor_tpt(t, hi, clauses, span)?);
            Tree::TypeBoundsTree { lo, hi, alias: None }
        }
        Type::ByName(r) => Tree::ByNameTypeTree { result: accessor_tpt(t, r, clauses, span)? },
        _ => return unsupported(t, span),
    };
    Some(t.ast.node(tree))
}

/// The path tree of term reference `p` in an accessor with parameter clauses `clauses`.
fn path(t: &mut Typer<'_>, p: TypeId, clauses: &[Clause], span: Span) -> Option<NodeId> {
    let (qualifier, name) = match *t.u.ty(p) {
        Type::Param(..) => return param_ref(t, p, clauses).map(|(_, r)| r),
        Type::Sym(Some(q), s) if !t.u.is_type_symbol(s) => (q, t.u.symbol(s).name.clone()),
        Type::TermRef(q, n) => (q, t.u.name(n).to_owned()),
        _ => return unsupported(t, span),
    };
    let qualifier = path(t, qualifier, clauses, span)?;
    let name = TName { name: t.name(&name), is_type: false };
    Some(t.ast.node(Tree::Select { qualifier, name }))
}

/// The name of parameter reference `p` to one of `clauses` and an identifier of it.
fn param_ref(t: &mut Typer<'_>, p: TypeId, clauses: &[Clause]) -> Option<(TName, NodeId)> {
    let (b, i) = t.u.param_ref(p)?;
    let clause = clauses.iter().find(|c| c.binder == Some(b))?;
    let is_type = clause.flags.is(f::TYPE_PARAM);
    let name = t.u.name(clause.params[i as usize].0).to_owned();
    let name = TName { name: t.name(&name), is_type };
    Some((name, t.ast.node(Tree::Ident { name })))
}

fn unsupported(t: &mut Typer<'_>, span: Span) -> Option<NodeId> {
    t.unsupported_at(span, "inline accessor of a method with a type built of its parameters");
    None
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
fn refers_to_locals(u: &mut Universe, tpe: TypeId, locals: &[SymbolId]) -> bool {
    let mut found = false;
    u.map_type(tpe, &mut |u, p| {
        found |= u.sym_of(p).is_some_and(|s| locals.contains(&s));
        None
    });
    found
}

/// Whether `tpe` refers to a parameter of `clauses`.
fn refers_to_params(u: &mut Universe, tpe: TypeId, clauses: &[Clause]) -> bool {
    let mut refers = false;
    u.map_type(tpe, &mut |u, part| {
        refers |= u.param_ref(part).is_some_and(|(b, _)| clauses.iter().any(|c| c.binder == Some(b)));
        None
    });
    refers
}
