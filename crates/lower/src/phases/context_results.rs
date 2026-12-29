// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ContextFunctionResults.scala
//! Methods whose results are context closures take the closures' parameters as their own, and
//! their calls the closures' arguments (dotty's `ContextFunctionResults`).

use super::context_calls::{Flattened, Index, flat_call};
use super::context_expansion::expand_body;
use super::context_library::{flatten, flatten_inherited};
use super::walk::subtrees;
use crate::{Lower, Result, unsupported};
use names::name_kinds;
use rustc_hash::FxHashSet;
use tasty::{Kind, SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree, context_result_count};

/// Flattens the methods of unit `root` whose right-hand sides are context closures of their
/// context function result types (dotty's `annotateContextResults`), those of other units its
/// classes inherit or its trees refer to that are flattened in their class files, and their calls;
/// refuses other references to them.
pub fn transform(l: &mut Lower, root: TNodeId) -> Result<()> {
    let trees = subtrees(l.tpd, root);
    let mut defined = FxHashSet::default();
    let mut own = FxHashSet::default();
    let mut inline_rhss = Vec::new();
    for &t in &trees {
        let Tree::DefDef { tpt, rhs, .. } = *l.tpd.tree(t) else { continue };
        let Some(m) = l.tpd.sym(t) else { continue };
        defined.insert(m);
        if l.u.symbol(m).flags.has(tasty::tags::INLINE) {
            inline_rhss.extend(rhs);
        }
        if l.u.is_context_function_type(l.tpd.tpe(tpt)) {
            let count = context_result_count(l.tpd, l.u, t);
            l.u.record_context_result_count(m, count);
            if count > 0 {
                own.insert(t);
            }
        }
    }
    flatten_inherited(l, &trees, &defined)?;

    let mut flattened: Vec<Flattened> = Vec::new();
    for t in trees {
        let Some(m) = l.tpd.sym(t) else { continue };
        let reference = matches!(l.tpd.tree(t), Tree::Ident { .. } | Tree::Select { .. });
        if reference && !defined.contains(&m) {
            let at = l.tpd.span(t);
            let other = flatten(l, m, at)?.filter(|_| flattened.iter().all(|f| f.m != m));
            flattened.extend(other.map(|(clauses, depth)| Flattened { m, clauses, depth }));
        } else if own.contains(&t) {
            let info = l.u.info(m);
            let clauses = super::context_bridges::clauses(l, info).len();
            let depth = integrate(l, t, m);
            l.context_results.insert(m, (info, depth));
            super::erased_context_results::rename_direct(l, m, info);
            flattened.push(Flattened { m, clauses, depth });
        }
    }

    let index = Index::new(&flattened);
    let mut handled: FxHashSet<TNodeId> = inline_rhss.into_iter().flat_map(|r| subtrees(l.tpd, r)).collect();
    handled.extend(integrate_calls(l, root, &flattened, &index));
    handled.extend(expand_super_accessors(l, root, &defined));
    refuse_references(l, root, &handled, &index)
}

/// Gives each call in unit `root` of a method of `flattened` through its context closures the
/// closures' arguments as arguments of its own; returns the references to the methods.
fn integrate_calls(l: &mut Lower, root: TNodeId, flattened: &[Flattened], index: &Index) -> Vec<TNodeId> {
    if flattened.is_empty() {
        return Vec::new();
    }
    let calls: Vec<_> =
        subtrees(l.tpd, root).into_iter().filter_map(|t| flat_call(l, t, flattened, index)).collect();
    let mut references = Vec::new();
    for (applies, r) in calls {
        references.push(r);
        for a in applies {
            let Tree::Apply { fun, args } = *l.tpd.tree(a) else { unreachable!("an apply") };
            let Tree::Select { qualifier, .. } = *l.tpd.tree(fun) else { unreachable!("a select") };
            l.tpd.get_mut(a).tree = applied_into_blocks(l, a, qualifier, args);
        }
    }
    references
}

/// Makes the super accessors with a body in unit `root`, those of a class for the classes nested in
/// it, return closures where they call flattened methods; returns the references to these methods.
fn expand_super_accessors(l: &mut Lower, root: TNodeId, defined: &FxHashSet<SymbolId>) -> Vec<TNodeId> {
    let flat = |l: &Lower, m| l.context_results.contains_key(&m);
    if !l.super_accessors.iter().any(|(acc, &(m, _))| defined.contains(acc) && flat(l, m)) {
        return Vec::new();
    }
    let mut references = Vec::new();
    for t in subtrees(l.tpd, root) {
        let Tree::DefDef { rhs: Some(rhs), .. } = *l.tpd.tree(t) else { continue };
        let Some(acc) = l.tpd.sym(t) else { continue };
        let Some((member, _)) = l.super_accessors.get(&acc).copied().filter(|&(m, _)| flat(l, m)) else {
            continue;
        };
        let class = l.u.symbol(acc).owner.expect("a super accessor's class");
        expand_body(l, t, (class, member));
        references.push(l.tpd.meth_part(rhs));
    }
    references
}

/// Refuses the references in unit `root` to flattened methods, `index` those it calls, but those
/// `handled` and those of returns, and to methods with a context function result of other units
/// not known to be flattened or not.
fn refuse_references(
    l: &mut Lower,
    root: TNodeId,
    handled: &FxHashSet<TNodeId>,
    index: &Index,
) -> Result<()> {
    let trees = subtrees(l.tpd, root);
    let returned: FxHashSet<TNodeId> = trees
        .iter()
        .filter_map(|&t| match *l.tpd.tree(t) {
            Tree::Return { from, .. } => Some(from),
            _ => None,
        })
        .collect();
    for t in trees {
        let reference = matches!(l.tpd.tree(t), Tree::Ident { .. } | Tree::Select { .. });
        if !reference || handled.contains(&t) || returned.contains(&t) {
            continue;
        }
        let Some(s) = l.tpd.sym(t) else { continue };
        if index.by_method.contains_key(&s)
            || has_context_result(l, s) && l.u.context_result_count(s).is_none()
        {
            return unsupported(l.tpd.span(t), "methods with context function results");
        }
    }
    Ok(())
}

/// Runs `run` with the methods `members` of their types before `ContextFunctionResults`.
pub fn unflattened<R>(l: &mut Lower, members: &[SymbolId], run: impl FnOnce(&mut Lower) -> R) -> R {
    let flat: Vec<(SymbolId, TypeId, TypeId)> = members
        .iter()
        .filter_map(|&m| l.context_results.get(&m).map(|&(before, _)| (m, l.u.info(m), before)))
        .collect();
    flat.iter().for_each(|&(m, _, before)| l.u.set_info(m, before));
    let result = run(l);
    flat.into_iter().for_each(|(m, now, _)| l.u.set_info(m, now));
    result
}

/// Gives the methods flattened in unit `l` lowers, those of libraries included, the types they had
/// before, which typing later units and lowering them needs.
pub fn restore(l: &mut Lower) {
    for (m, (before, _)) in std::mem::take(&mut l.context_results) {
        l.u.set_info(m, before);
    }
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
    l.u.is_context_function_type(t)
}

/// Moves the parameters and bodies of the context closures of method definition `def` of `m`
/// into it; returns how many there were (dotty's `contextResultCount`, `integrateContextResults`).
fn integrate(l: &mut Lower, def: TNodeId, m: SymbolId) -> usize {
    let Tree::DefDef { name, paramss, mut tpt, rhs: Some(mut rhs) } = *l.tpd.tree(def) else {
        unreachable!("a method with a body")
    };
    let mut clauses = l.tpd.clause_items(paramss).to_vec();
    let (mut anons, mut context_params) = (Vec::new(), Vec::<Vec<SymbolId>>::new());
    while l.u.is_context_function_type(l.tpd.tpe(tpt)) {
        let Some(anon_def) = l.tpd.closure_def(rhs) else { break };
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

/// The tree of call `a` of `fun` to `args`, pushed into `fun`'s blocks, as named arguments give
/// them (dotty's `app` in `Erasure.Typer.typedApply`).
fn applied_into_blocks(l: &mut Lower, a: TNodeId, fun: TNodeId, args: typer::tpd::List) -> Tree {
    let Tree::Block { stats, expr } = *l.tpd.tree(fun) else { return Tree::Apply { fun, args } };
    let inner = applied_into_blocks(l, a, expr, args);
    let (span, tpe) = (l.tpd.span(a), l.tpd.get(a).tpe);
    let expr = l.tpd.node(inner, span, tpe, None);
    Tree::Block { stats, expr }
}
