// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/AccessProxies.scala
//! The parameter clauses of inline accessors and the accessed member applied to them (dotty's
//! `accessorDef`).

use super::super::Typer;
use super::accessor_types::Clause;
use syntax::ast::flags as f;
use syntax::ast::modifiers::Modifiers;
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::{SymbolId, Type, TypeId, Universe};

/// Determines the parameter clauses of method type `info`, which is left at the method's result,
/// with the parameters `symbols` of its value clauses, none of a method read from TASTy.
pub fn method_clauses(u: &Universe, info: &mut TypeId, symbols: Vec<Vec<SymbolId>>) -> Vec<Clause> {
    let mut clauses = Vec::new();
    let mut symbols = symbols.into_iter();
    while let Type::Poly { binder, params, result: r } | Type::Method { binder, params, result: r, .. } =
        *u.ty(*info)
    {
        let flags = match *u.ty(*info) {
            Type::Poly { .. } => f::TYPE_PARAM,
            Type::Method { contextual: true, .. } => f::TERM_PARAM.or(f::GIVEN),
            Type::Method { implicit: true, .. } => f::TERM_PARAM.or(f::IMPLICIT),
            _ => f::TERM_PARAM,
        };
        let syms = if flags.is(f::TYPE_PARAM) { None } else { symbols.next() };
        let params = u.params_of(params).to_vec();
        clauses.push(Clause { binder: Some(binder), params, syms: syms.unwrap_or_default(), flags });
        *info = r;
    }
    clauses
}

/// Makes the parameters of the last of `clauses`, whose types may refer to the parameters of all.
pub fn accessor_params(t: &mut Typer<'_>, clauses: &[Clause]) -> Vec<NodeId> {
    let Some(clause) = clauses.last() else { return Vec::new() };
    let is_type = clause.flags.is(f::TYPE_PARAM);
    let mut params = Vec::new();
    for &(pname, ptype) in &clause.params {
        let pname = t.u.name(pname).to_owned();
        let name = TName { name: t.name(&pname), is_type };
        let elem = if is_type { None } else { t.repeated_elem(ptype) };
        let written = elem.and_then(|e| t.repeated_written(e)).unwrap_or(ptype);
        let tpt = t.accessor_tpt(written, clauses);
        let mods = t.ast.mods(Modifiers::with_flags(clause.flags));
        params.push(match is_type {
            true => t.ast.node(Tree::TypeDef { name, rhs: tpt, mods }),
            false => t.ast.node(Tree::ValDef { name, tpt, rhs: None, mods }),
        });
    }
    params
}

/// Applies `fun` to the parameters of `clause`, repeated ones passed on as `xs*`.
pub fn applied_to_params(t: &mut Typer<'_>, fun: NodeId, clause: &Clause, at: Span) -> NodeId {
    let is_type = clause.flags.is(f::TYPE_PARAM);
    let mut args = Vec::new();
    for &(pname, ptype) in &clause.params {
        let pname = t.u.name(pname).to_owned();
        let name = TName { name: t.name(&pname), is_type };
        let arg = t.ast.node(Tree::Ident { name });
        args.push(match !is_type && t.repeated_elem(ptype).is_some() {
            true => t.spread(arg, at),
            false => arg,
        });
    }
    let args = t.ast.list(&args);
    let applied = match is_type {
        true => t.ast.node(Tree::TypeApply { fun, args }),
        false => t.ast.node(Tree::Apply { fun, args }),
    };
    if clause.flags.is(f::GIVEN) || clause.flags.is(f::IMPLICIT) {
        t.ast.add_attrs(applied, syntax::ast::Attrs::USING_APPLY);
    }
    applied
}

/// Makes the assignment of the parameter of setter clause `clause` to `lhs`.
pub fn assigned_param(t: &mut Typer<'_>, lhs: NodeId, clause: &Clause) -> NodeId {
    let pname = t.u.name(clause.params[0].0).to_owned();
    let name = TName { name: t.name(&pname), is_type: false };
    let rhs = t.ast.node(Tree::Ident { name });
    t.ast.node(Tree::Assign { lhs, rhs })
}
