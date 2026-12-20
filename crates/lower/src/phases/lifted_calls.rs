// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LambdaLift.scala
//! Calls of lifted local methods: they call the lifted method with the captured values first; a
//! reference to a local method without parameter lists becomes such a call.

use super::adapt::from_start;
use super::lambda_lift::Function;
use super::lifted::Method;
use super::local_free::is_method;
use super::walk::children;
use crate::{Lower, Result, unsupported};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{List, TNodeId, Tree};

/// Makes the calls of the local methods among `functions` in definition `td` of `class`, and the
/// references to those without parameter lists, call their `methods` with the captured values
/// first, those narrowed into an enclosing class from outside them through the enclosing
/// instance, read from its field in a method or function, else from the constructor's parameter.
pub fn calls(
    l: &mut Lower,
    (td, class): (TNodeId, SymbolId),
    functions: &[Function],
    methods: &[Method],
) -> Result<()> {
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    for stat in children(l.tpd, template) {
        let in_method = matches!(l.tpd.tree(stat), Tree::DefDef { .. }) && is_method(l, l.tpd.sym(stat));
        let mut todo = vec![(stat, None, in_method)];
        while let Some((t, around, in_method)) = todo.pop() {
            if let Some((i, reference, args)) = call_of(l, t, functions) {
                let span = l.tpd.span(reference);
                let captured: Vec<TNodeId> =
                    functions[i].captured.iter().map(|&s| l.ident(s, Span::NONE)).collect();
                let home = l.u.symbol(methods[i].sym).owner.unwrap_or(class);
                let receiver = match functions[i].into {
                    Some(c) if around == Some(c) || c == class || l.u.is_static_module(c) => l.this(c, span),
                    Some(_) if around.is_some() => {
                        return unsupported(span, "local functions narrowed into different classes");
                    }
                    Some(c) => super::outer_fields::outer_path(l, (td, class), c, in_method, span)?,
                    None => l.this(l.initial_owner(methods[i].sym).unwrap_or(home), span),
                };
                redirect(l, t, (receiver, &functions[i], &methods[i]), reference, captured, args);
            }
            if matches!(l.tpd.tree(t), Tree::TypeDef { .. }) {
                continue;
            }
            let function = functions.iter().find(|f| f.def == t);
            let in_method = in_method || function.is_some();
            let around = function.map_or(around, |f| f.into);
            let mut next = Vec::new();
            push_terms_in(l, t, &mut next);
            todo.extend(next.into_iter().map(|c| (c, around, in_method)));
        }
    }
    Ok(())
}

/// Pushes the children of `t` but the method a return returns from onto `todo`.
pub fn push_terms_in(l: &Lower, t: TNodeId, todo: &mut Vec<TNodeId>) {
    match *l.tpd.tree(t) {
        Tree::Return { expr, .. } => todo.push(expr),
        _ => todo.extend(children(l.tpd, t)),
    }
}

/// The index among `functions` of the local method `t` calls or refers to without parameter
/// lists, the reference past type arguments, and the arguments.
pub fn call_of(l: &Lower, t: TNodeId, functions: &[Function]) -> Option<(usize, TNodeId, Vec<TNodeId>)> {
    let (fun, args) = match *l.tpd.tree(t) {
        Tree::Apply { fun, args } => (fun, Some(args)),
        _ => (t, None),
    };
    let reference = super::walk::without_type_args(l.tpd, fun);
    if !matches!(l.tpd.tree(reference), Tree::Ident { .. }) {
        return None;
    }
    let i = l.tpd.sym(reference).and_then(|s| functions.iter().position(|f| f.sym == s))?;
    let call = functions[i].closure.is_none() && (fun != t || is_parameterless(l, functions[i].def));
    call.then(|| (i, reference, args.map_or_else(Vec::new, |a| l.tpd.items(a).to_vec())))
}

/// Makes call or reference `t` of function `f` call `method` on `receiver`, with `captured` then
/// `args`.
pub fn redirect(
    l: &mut Lower,
    t: TNodeId,
    (receiver, f, method): (TNodeId, &Function, &Method),
    reference: TNodeId,
    captured: Vec<TNodeId>,
    args: Vec<TNodeId>,
) {
    let fun = l.select(receiver, method.sym, l.tpd.span(reference));
    make_call(l, t, f.sym, reference, fun, captured.into_iter().chain(args).collect());
    l.recopy(t);
}

/// Makes call or reference `t` of method `m` through `reference` apply `fun` to `args`.
pub fn make_call(
    l: &mut Lower,
    t: TNodeId,
    m: SymbolId,
    reference: TNodeId,
    fun: TNodeId,
    args: Vec<TNodeId>,
) {
    let span = l.tpd.span(reference);
    let args = l.tpd.list(&args);
    if !matches!(l.tpd.tree(t), Tree::Apply { .. }) {
        let info = super::lifted::value_info(l, m);
        let result = l.u.by_name(info).unwrap_or(info);
        (l.tpd.get_mut(t).sym, l.tpd.get_mut(t).tpe) = (None, Some(result));
        l.tpd.get_mut(t).span = from_start(span);
    }
    l.tpd.get_mut(t).tree = Tree::Apply { fun, args };
}

/// Whether method definition `def` has no value parameter lists.
fn is_parameterless(l: &Lower, def: TNodeId) -> bool {
    let Tree::DefDef { paramss, .. } = *l.tpd.tree(def) else { return false };
    let type_clause =
        |&c: &List| l.tpd.items(c).first().is_some_and(|&p| matches!(l.tpd.tree(p), Tree::TypeDef { .. }));
    l.tpd.clause_items(paramss).iter().all(type_clause)
}
