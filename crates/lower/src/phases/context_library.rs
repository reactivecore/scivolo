// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//   compiler/src/dotty/tools/dotc/transform/ContextFunctionResults.scala
//! The methods of libraries and of earlier units whose class files have context parameters of their
//! results as their own (dotty's `integrateContextResults` in `eraseInfo`).

use super::context_results::{synthetic_names, with_result};
use crate::Lower;
use rustc_hash::FxHashSet;
use tasty::{Kind, SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree};

/// Flattens the methods that the classes of a unit of trees `trees` inherit from classes outside
/// it, also the classes lambdas of single abstract method types become, `defined` the unit's
/// methods.
pub fn flatten_inherited(l: &mut Lower, trees: &[TNodeId], defined: &FxHashSet<SymbolId>) {
    let mut classes: Vec<SymbolId> = Vec::new();
    for &t in trees {
        match *l.tpd.tree(t) {
            Tree::TypeDef { .. } if l.tpd.class_template(t).is_some() => {
                classes.extend(l.tpd.sym(t).filter(|&c| !l.u.is_trait(c)));
            }
            Tree::Closure { tpt: Some(tpt), .. } => {
                let sam = l.u.dealias(l.tpd.tpe(tpt));
                let sam = l.u.without_refinements(sam).0;
                classes.extend(l.u.class_symbol(sam));
            }
            _ => {}
        }
    }
    let mut seen = FxHashSet::default();
    for class in classes {
        for base in l.u.linearization(class) {
            if !seen.insert(base) {
                continue;
            }
            for m in l.u.decls(base).unwrap_or_default() {
                if l.u.symbol(m).kind == Kind::Def && !defined.contains(&m) {
                    flatten(l, m);
                }
            }
        }
    }
}

/// Flattens the type of method `m` of another unit unless done before, recording its type before;
/// returns how many clauses it had and how many closures it takes, `None` if none.
pub fn flatten(l: &mut Lower, m: SymbolId) -> Option<(usize, usize)> {
    if let Some(&(before, d)) = l.context_results.get(&m) {
        return Some((super::context_bridges::clauses(l, before).len(), d));
    }
    let depth = l.u.context_result_count(m).filter(|&d| d > 0)?;
    let info = l.u.info(m);
    let clauses = super::context_bridges::clauses(l, info).len();
    let mut result = l.u.result_type(info);
    let mut methods = Vec::new();
    for _ in 0..depth {
        let method = function_method(l, result)?;
        methods.push(synthetic_names(l, method));
        result = l.u.method(method)?.result;
    }
    let inner = methods.into_iter().rev().reduce(|inner, outer| with_result(l, outer, inner))?;
    let flat = with_result(l, info, inner);
    l.u.set_info(m, flat);
    l.context_results.insert(m, (info, depth));
    super::erased_context_results::rename_direct(l, m, info);
    Some((clauses, depth))
}

/// Determines the method type of context function type `t`: `(using A): B` of `A ?=> B`, of
/// `(x: A) ?=> x.T` and of a function with erased parameters the type of its `apply` (dotty's
/// `FunctionTypeOfMethod`).
pub fn function_method(l: &mut Lower, t: TypeId) -> Option<TypeId> {
    if !l.u.is_context_function_type(t) {
        return None;
    }
    let function = l.u.dealias(t);
    if let Type::Refined(_, _, info) = *l.u.ty(function) {
        return l.u.method(info).is_some().then_some(info);
    }
    let args = l.u.applied(function)?.1.to_vec();
    let (&result, params) = args.split_last()?;
    let binder = l.u.fresh_binder();
    let empty = l.u.intern_name("");
    let params: Vec<_> = params.iter().map(|&p| (empty, p)).collect();
    Some(l.u.intern_method(binder, &params, result, false, true))
}
