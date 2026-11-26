// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ContextFunctionResults.scala
//! Methods whose results are context closures take the closures' parameters as their own, and
//! their calls the closures' arguments (dotty's `ContextFunctionResults`).

use super::erased_context_results::is_erased_context_function;
use super::function_classes::function_class_arity;
use super::walk::subtrees;
use crate::{Lower, Result, unsupported};
use names::{name_kinds, nme};
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::{Kind, SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree};

/// A flattened method: its symbol, its original parameter clauses, how many closures.
struct Flattened {
    m: SymbolId,
    clauses: usize,
    depth: usize,
}

/// The indices in the flattened methods of each method, and their largest number of closures.
struct Index {
    by_method: FxHashMap<SymbolId, Vec<usize>>,
    max_depth: usize,
}

impl Index {
    fn new(flattened: &[Flattened]) -> Self {
        let mut by_method = FxHashMap::<SymbolId, Vec<usize>>::default();
        flattened.iter().enumerate().for_each(|(i, f)| by_method.entry(f.m).or_default().push(i));
        Index { by_method, max_depth: flattened.iter().map(|f| f.depth).max().unwrap_or(0) }
    }
}

/// Flattens the methods of unit `root` whose right-hand sides are context closures of their
/// context function result types (dotty's `annotateContextResults`), the library methods
/// annotated `ContextResultCount`, and their calls; refuses those overriding or overridden by
/// methods flattened otherwise but abstract ones, and other references to them.
pub fn transform(l: &mut Lower, root: TNodeId) -> Result<()> {
    let mut defs = Vec::new();
    let mut counts = FxHashMap::default();
    let mut inline_rhss = Vec::new();
    let trees = subtrees(l.tpd, root);
    for &t in &trees {
        let Tree::DefDef { tpt, rhs, .. } = *l.tpd.tree(t) else { continue };
        let Some(m) = l.tpd.sym(t) else { continue };
        defs.push(m);
        if l.u.symbol(m).flags.has(tasty::tags::INLINE) {
            inline_rhss.extend(rhs);
        }
        let count = rhs.map_or(0, |rhs| context_result_count(l, tpt, rhs));
        if count > 0 && l.u.symbol(m).name != nme::ANON_FUN {
            counts.insert(m, (t, count));
        }
    }
    let defined: FxHashSet<SymbolId> = defs.iter().copied().collect();
    let mut flattened = Vec::new();
    for t in trees {
        let Some(m) = l.tpd.sym(t) else { continue };
        let library = super::context_library::flatten_reference(l, t, m);
        let new = library.filter(|_| flattened.iter().all(|f: &Flattened| f.m != m));
        flattened.extend(new.map(|(clauses, depth)| Flattened { m, clauses, depth }));
        if !counts.get(&m).is_some_and(|&(d, _)| d == t) {
            continue;
        }
        if !super::context_bridges::overrides_alike(l, m, &defs, &counts) {
            return unsupported(
                l.tpd.span(t),
                "overriding methods with context function results flattened otherwise",
            );
        }
        let info = l.u.info(m);
        let clauses = super::context_bridges::clauses(l, info).len();
        let depth = integrate(l, t, m);
        l.context_results.insert(m, (info, depth));
        super::erased_context_results::rename_direct(l, m, info);
        flattened.push(Flattened { m, clauses, depth });
    }
    let index = Index::new(&flattened);
    let calls: Vec<_> = match flattened.is_empty() {
        true => Vec::new(),
        false => {
            subtrees(l.tpd, root).into_iter().filter_map(|t| flat_call(l, t, &flattened, &index)).collect()
        }
    };
    let mut handled: FxHashSet<TNodeId> = inline_rhss.into_iter().flat_map(|r| subtrees(l.tpd, r)).collect();
    for (applies, r) in calls {
        handled.insert(r);
        for a in applies {
            let Tree::Apply { fun, args } = *l.tpd.tree(a) else { unreachable!("an apply") };
            let Tree::Select { qualifier, .. } = *l.tpd.tree(fun) else { unreachable!("a select") };
            l.tpd.get_mut(a).tree = applied_into_blocks(l, a, qualifier, args);
        }
    }
    for t in subtrees(l.tpd, root) {
        if let Tree::Return { from, .. } = *l.tpd.tree(t) {
            handled.insert(from);
        }
        if !matches!(l.tpd.tree(t), Tree::Ident { .. } | Tree::Select { .. }) || handled.contains(&t) {
            continue;
        }
        let Some(s) = l.tpd.sym(t) else { continue };
        let other_unit = !defined.contains(&s) && l.u.symbol(s).tree.is_none() && has_context_result(l, s);
        if index.by_method.contains_key(&s) || is_annotated(l, s) || other_unit {
            return unsupported(l.tpd.span(t), "methods with context function results");
        }
    }
    Ok(())
}

/// Whether `s` is a method whose final result type is a context function.
fn has_context_result(l: &mut Lower, s: SymbolId) -> bool {
    if l.u.symbol(s).kind != Kind::Def {
        return false;
    }
    let mut t = l.u.info(s);
    while let Type::Poly { result, .. } | Type::Method { result, .. } = *l.u.ty(t) {
        t = result;
    }
    is_context_function(l, t)
}

/// How many context closures the right-hand side `rhs` of a method of result type tree `tpt`
/// nests (dotty's `contextResultCount`).
fn context_result_count(l: &mut Lower, mut tpt: TNodeId, mut rhs: TNodeId) -> usize {
    let mut n = 0;
    while is_context_function(l, l.tpd.tpe(tpt)) {
        let Some(anon_def) = closure_def(l, rhs) else { break };
        let Tree::DefDef { tpt: at, rhs: Some(ar), .. } = *l.tpd.tree(anon_def) else { break };
        (n, tpt, rhs) = (n + 1, at, ar);
    }
    n
}

/// Moves the parameters and bodies of the context closures of method definition `def` of `m`
/// into it; returns how many there were (dotty's `contextResultCount`, `integrateContextResults`).
fn integrate(l: &mut Lower, def: TNodeId, m: SymbolId) -> usize {
    let Tree::DefDef { name, paramss, mut tpt, rhs: Some(mut rhs) } = *l.tpd.tree(def) else {
        unreachable!("a method with a body")
    };
    let mut clauses = l.tpd.clause_items(paramss).to_vec();
    let (mut anons, mut context_params) = (Vec::new(), Vec::<Vec<SymbolId>>::new());
    while is_context_function(l, l.tpd.tpe(tpt)) {
        let Some(anon_def) = closure_def(l, rhs) else { break };
        let Tree::DefDef { paramss: ap, tpt: at, rhs: Some(ar), .. } = *l.tpd.tree(anon_def) else {
            unreachable!("a closure's method")
        };
        clauses.extend_from_slice(l.tpd.clause_items(ap));
        let own = l.tpd.clause_items(ap).iter().flat_map(|&c| l.tpd.items(c).to_vec());
        context_params.push(own.filter_map(|p| l.tpd.sym(p)).collect());
        anons.push(l.tpd.sym(anon_def).expect("a closure's method symbol"));
        (tpt, rhs) = (at, ar);
    }
    super::context_returns::integrate_returns(l, rhs, m, &context_params);
    let params: Vec<TNodeId> = clauses.iter().flat_map(|&c| l.tpd.items(c).to_vec()).collect();
    for t in params.into_iter().chain(subtrees(l.tpd, rhs)) {
        let Some(s) = l.tpd.sym(t) else { continue };
        if l.u.symbol(s).owner.is_some_and(|o| anons.contains(&o)) {
            l.u.set_owner(s, m);
        }
    }
    let last = l.u.info(*anons.last().expect("a context closure"));
    let mut info = synthetic_names(l, last);
    for &a in anons.iter().rev().skip(1) {
        let outer = l.u.info(a);
        let outer = synthetic_names(l, outer);
        info = with_result(l, outer, info);
    }
    let own = l.u.info(m);
    let info = with_result(l, own, info);
    l.u.set_info(m, info);
    let paramss = l.tpd.clauses(&clauses);
    let node = l.tpd.get_mut(def);
    node.tree = Tree::DefDef { name, paramss, tpt, rhs: Some(rhs) };
    node.tpe = Some(info);
    anons.len()
}

/// Method type `t` with its parameters named `x$0`, `x$1`, … (a context function's method type).
pub fn synthetic_names(l: &mut Lower, t: TypeId) -> TypeId {
    let Some(m) = l.u.method(t) else { return t };
    let (binder, result, implicit, contextual) = (m.binder, m.result, m.implicit, m.contextual);
    let params = m.params.to_vec();
    let params: Vec<_> = params
        .into_iter()
        .enumerate()
        .map(|(i, (_, p))| (l.u.intern_name(&name_kinds::synthetic_param(i)), p))
        .collect();
    l.u.intern_method(binder, &params, result, implicit, contextual)
}

/// Method type `t` with its final result `result`.
pub fn with_result(l: &mut Lower, t: TypeId, result: TypeId) -> TypeId {
    let t = match *l.u.ty(t) {
        Type::Poly { binder, params, result: r } => {
            Type::Poly { binder, params, result: with_result(l, r, result) }
        }
        Type::Method { binder, params, result: r, implicit, contextual } => {
            Type::Method { binder, params, result: with_result(l, r, result), implicit, contextual }
        }
        _ => return result,
    };
    l.u.intern_type(t)
}

/// The `apply` calls of a call `t` of a flattened method through its context closures,
/// innermost first, and the reference to the method, the first of `flattened` it calls.
fn flat_call(
    l: &mut Lower,
    t: TNodeId,
    flattened: &[Flattened],
    index: &Index,
) -> Option<(Vec<TNodeId>, TNodeId)> {
    let (by_method, max_depth) = (&index.by_method, index.max_depth);
    let (mut applies, mut r, mut found) = (Vec::new(), t, None::<(usize, TNodeId)>);
    loop {
        let mut inner = r;
        while let Tree::Block { expr, .. } = *l.tpd.tree(inner) {
            inner = expr;
        }
        let depth = applies.len();
        let first = reference(l, inner).and_then(|(m, clauses)| {
            let fits = |&&i: &&usize| flattened[i].depth == depth && flattened[i].clauses == clauses;
            by_method.get(&m)?.iter().find(fits).copied()
        });
        if let Some(i) = first.filter(|&i| found.is_none_or(|(j, _)| i < j)) {
            found = Some((i, inner));
        }
        if depth == max_depth {
            break;
        }
        let Tree::Apply { fun, .. } = *l.tpd.tree(r) else { break };
        let Tree::Select { qualifier, .. } = *l.tpd.tree(fun) else { break };
        if !is_context_apply(l, fun) {
            break;
        }
        applies.push(r);
        r = qualifier;
    }
    let (i, inner) = found?;
    applies.truncate(flattened[i].depth);
    applies.reverse();
    Some((applies, l.tpd.meth_part(inner)))
}

/// The tree of call `a` of `fun` to `args`, pushed into `fun`'s blocks, as named arguments give
/// them (dotty's `app` in `Erasure.Typer.typedApply`).
fn applied_into_blocks(l: &mut Lower, a: TNodeId, fun: TNodeId, args: typer::tpd::List) -> Tree {
    let Tree::Block { stats, expr } = *l.tpd.tree(fun) else { return Tree::Apply { fun, args } };
    let inner = applied_into_blocks(l, a, expr, args);
    let (span, tpe) = (l.tpd.span(a), l.tpd.get(a).tpe);
    let expr = l.tpd.node(inner, span, tpe, None);
    Tree::Block { stats, expr }
}

/// The method `t` applies and to how many parameter clauses.
fn reference(l: &Lower, mut t: TNodeId) -> Option<(SymbolId, usize)> {
    let mut applied = 0;
    loop {
        match *l.tpd.tree(t) {
            Tree::Apply { fun, .. } => (applied, t) = (applied + 1, fun),
            Tree::TypeApply { fun, .. } => t = fun,
            Tree::Ident { .. } | Tree::Select { .. } => return Some((l.tpd.sym(t)?, applied)),
            _ => return None,
        }
    }
}

/// Whether `t` selects the `apply` of a `ContextFunctionN` or of a context function type with
/// erased parameters.
fn is_context_apply(l: &mut Lower, t: TNodeId) -> bool {
    let Some(s) = l.tpd.sym(t) else {
        let Some((prefix, name)) = l.u.term_ref(l.tpd.tpe(t)) else { return false };
        return l.u.name(name) == nme::APPLY && is_erased_context_function(l, prefix);
    };
    let owner = l.u.symbol(s).owner;
    l.u.symbol(s).name == nme::APPLY
        && owner.and_then(|c| function_class_arity(l, c)).is_some_and(|(_, context)| context)
}

/// Whether library method `s` is annotated `ContextResultCount`.
fn is_annotated(l: &mut Lower, s: SymbolId) -> bool {
    l.u.symbol(s).tree.is_some() && l.u.is_annotated(s, "scala.annotation.internal.ContextResultCount")
}

/// Whether `t` is a `ContextFunctionN` type, or a context function type with erased parameters.
pub fn is_context_function(l: &mut Lower, t: TypeId) -> bool {
    let t = l.u.dealias(t);
    let mut base = t;
    while let Type::Refined(parent, name, _) = *l.u.ty(base)
        && l.u.name(name) == nme::APPLY
    {
        base = parent;
    }
    let Some((tycon, _)) = l.u.applied(base) else { return is_erased_context_function(l, t) };
    let class = l.u.class_symbol(tycon);
    class.and_then(|c| function_class_arity(l, c)).is_some_and(|(_, context)| context)
}

/// The method definition `t` is a closure of, in blocks without statements (dotty's
/// `closureDef`).
pub fn closure_def(l: &Lower, t: TNodeId) -> Option<TNodeId> {
    let Tree::Block { stats, expr } = *l.tpd.tree(t) else { return None };
    match l.tpd.items(stats) {
        [] => closure_def(l, expr),
        &[def] => {
            let is_closure =
                matches!(*l.tpd.tree(expr), Tree::Closure { meth, .. } if l.tpd.sym(meth) == l.tpd.sym(def));
            is_closure.then_some(def)
        }
        _ => None,
    }
}
