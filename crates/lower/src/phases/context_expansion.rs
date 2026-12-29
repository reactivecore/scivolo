// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//! The calls of flattened methods where their context functions are wanted, as closures (dotty's
//! `etaExpandCFT`).

use super::context_library::function_method;
use super::context_results::synthetic_names;
use crate::Lower;
use crate::definitions::symbol;
use names::nme;
use syntax::ast::Span;
use tasty::tags::SYNTHETIC;
use tasty::{Flags, Kind, SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree};

/// Expands the body of method definition `def` of `class`, a call of its member `target` with the
/// parameters it is written with, to closures over the context parameters of the result of `target`
/// that its class file has as its own: `(x$0: A) ?=> super.m(x)(x$0)` for `super.m(x)` with
/// `def m(x: Int): A ?=> B = …`; as in dotty but that the context functions `target` returns as
/// values are not expanded. Leaves the body if `target` is not flattened.
pub fn expand_body(l: &mut Lower, def: TNodeId, (class, target): (SymbolId, SymbolId)) {
    let Some(&(_, depth)) = l.context_results.get(&target) else { return };
    let Tree::DefDef { name, paramss, tpt, rhs: Some(call) } = *l.tpd.tree(def) else { return };
    let owner = l.tpd.sym(def).expect("a method's symbol");
    let Some(mut result) = l.unflattened_info(class, target) else { return };

    let mut bounds = Vec::new();
    loop {
        match *l.u.ty(result) {
            Type::Poly { binder, params, result: r } => {
                bounds.push((binder, l.u.params_of(params).iter().map(|&(_, b)| b).collect()));
                result = r;
            }
            Type::Method { result: r, .. } => result = r,
            _ => break,
        }
    }
    let function = l.u.upper_bound(result, &bounds);
    let rhs = closures(l, owner, (function, depth), call, l.tpd.span(def));
    l.tpd.get_mut(def).tree = Tree::DefDef { name, paramss, tpt, rhs: Some(rhs) };
}

/// The closure of context function type `function` in `owner` that applies `call` to its
/// parameters, itself `depth - 1` such closures; `call` if `depth` is 0.
fn closures(
    l: &mut Lower,
    owner: SymbolId,
    (function, depth): (TypeId, usize),
    call: TNodeId,
    span: Span,
) -> TNodeId {
    let method = if depth == 0 { None } else { function_method(l, function) };
    let Some(method) = method else { return call };
    let method = synthetic_names(l, method);
    let anon = l.u.define(symbol(nme::ANON_FUN, Kind::Def, owner, Flags::default().with(SYNTHETIC)));
    l.u.set_info(anon, method);
    l.u.record_context_result_count(anon, 0);

    let m = l.u.method(method).expect("a method type");
    let (binder, names, params, result) = (m.binder, m.names(), m.params.to_vec(), m.result);
    let (mut defs, mut args, mut refs) = (Vec::new(), Vec::new(), Vec::new());
    for (name, tpe) in params {
        let name = l.u.name(name).to_owned();
        let p = l.u.define(symbol(&name, Kind::Param, anon, Flags::default()));
        l.u.set_info(p, tpe);
        refs.push(l.u.intern_type(Type::Sym(None, p)));
        if !l.u.is_erased_param(tpe) {
            defs.push(l.param_def(p, span));
            args.push(l.ident(p, span));
        }
    }
    let result = l.u.subst(result, binder, &names, &refs);

    let applied = l.apply(call, &args, result, span);
    let body = closures(l, anon, (result, depth - 1), applied, span);
    let tpt = l.type_tree(result, span);
    let def = l.method_def(anon, &defs, tpt, body, span);
    let (meth, env) = (l.ident(anon, span), l.tpd.list(&[]));
    let closure = l.tpd.node(Tree::Closure { env, meth, tpt: None }, span, Some(function), None);
    l.block(&[def], closure, span)
}
