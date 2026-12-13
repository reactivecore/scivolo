// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LambdaLift.scala
//! The methods lifted from lambdas and local methods: named `<owner>$$anonfun$N` and `f$N` from
//! the outermost function in, taking proxies `x$N` of the captured values first; static unless
//! they need an instance. Calls of local methods pass the captured values.

use super::closures::{Plan, plan, rewrite};
use super::lambda_lift::Function;
use super::lift_names::prefix;
use super::narrowed::home;
use super::proxy_names::Adapted;
use super::walk::children;
use crate::definitions::{symbol, type_ref};
use crate::{Lower, Result};
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use tasty::tags::{ARTIFACT, FINAL, PRIVATE, STATIC};
use tasty::{Flags, Kind, NameId, SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree};

/// A lifted method: its symbol, the proxies of the captured values and the parameter holding the
/// arguments of a lambda of more parameters than the library's function arities.
pub struct Method {
    pub sym: SymbolId,
    pub proxies: Vec<SymbolId>,
    pub all_args: Option<SymbolId>,
}

/// The methods of `functions` of `class`, named as the functions until `lift`.
pub fn methods(l: &mut Lower, class: SymbolId, functions: &[Function]) -> Result<Vec<Method>> {
    let mut methods = Vec::new();
    for f in functions {
        let (params, result) = signature(l, f)?;
        let name = l.u.symbol(f.sym).name.clone();
        let bunched = super::bunched::is_bunched(l, f, params.len())?;
        let params: Vec<(NameId, TypeId)> = match bunched {
            true => vec![super::bunched::param(l)],
            false => params.iter().map(|&(p, t)| (l.u.interned_name(p), t)).collect(),
        };
        let instance = f.instance(l);
        let mut method = define(l, home(l, class, f), &name, &f.captured, &params, result, instance);
        if bunched {
            method.all_args = Some(super::bunched::define(l, method.sym));
        }
        if l.lazies.local_accessors.contains(&f.sym) {
            l.lazies.local_accessors.insert(method.sym);
        }
        if let Some(owner) = l.u.symbol(f.sym).owner {
            l.lifted.from.insert(method.sym, owner);
        }
        super::static_lifts::mark(l, method.sym, f);
        if l.u.symbol(f.sym).flags.has(ARTIFACT) && !l.is_bridge_closure(method.sym) {
            let flags = l.u.symbol(method.sym).flags.with(ARTIFACT);
            l.u.set_flags(method.sym, flags);
        }
        l.lifted.to.insert(f.sym, method.sym);
        methods.push(method);
    }
    Ok(methods)
}

/// Orders the indices of `functions`, each after the functions in it.
pub fn post_order(functions: &[Function]) -> Vec<usize> {
    fn visit(functions: &[Function], i: Option<usize>, out: &mut Vec<usize>) {
        for j in (0..functions.len()).filter(|&j| functions[j].parent == i) {
            visit(functions, Some(j), out);
            out.push(j);
        }
    }
    let mut out = Vec::new();
    visit(functions, None, &mut out);
    out
}

/// The value parameters with their types and the result type of function `f`, its references to
/// the parameters by their symbols.
fn signature(l: &mut Lower, f: &Function) -> Result<(Vec<(SymbolId, TypeId)>, TypeId)> {
    let info = value_info(l, f.sym);
    let mut result = l.u.by_name(info).unwrap_or(info);
    let syms = params(l, f.def);
    let mut binders = Vec::new();
    while let Type::Method { result: r, .. } | Type::Poly { result: r, .. } = *l.u.ty(result) {
        if let Some(m) = l.u.method(result) {
            binders.push((m.binder, m.names()));
        }
        result = r;
    }
    let mut at = 0;
    for (binder, names) in binders {
        let refs: Vec<TypeId> =
            syms.iter().skip(at).take(names.len()).map(|&p| l.u.intern_type(Type::Sym(None, p))).collect();
        result = l.u.subst(result, binder, &names, &refs);
        at += names.len();
    }
    let params = syms.into_iter().map(|p| (p, l.u.info(p))).collect();
    Ok((params, result))
}

/// The type of local method `m` past its type parameters.
pub fn value_info(l: &mut Lower, m: SymbolId) -> TypeId {
    let info = l.u.info(m);
    l.u.strip_poly(info)
}

/// Lifts named `methods` of `functions` of `class` of definition `td`, inner functions first,
/// each lambda's followed by its `$adapted` method, and the proxies of the `$adapted` methods, to
/// name last in the unit; the lambdas' blocks become closures, the local methods leave their
/// blocks and calls of them in `td` call the lifted methods. `in_match_values` are the functions
/// in the values `PatternMatcher` bound.
pub fn lift(
    l: &mut Lower,
    (td, class): (TNodeId, SymbolId),
    functions: &[Function],
    methods: &[Method],
    in_match_values: &FxHashSet<SymbolId>,
) -> Result<(Vec<TNodeId>, Vec<Adapted>)> {
    let mut plans: Vec<Option<Plan>> = Vec::new();
    let defined = definition_spans(l, td);
    for (f, method) in functions.iter().zip(methods) {
        let (mut params, result) = signature(l, f)?;
        if let Some(all) = method.all_args {
            params = vec![(all, l.u.info(all))];
        }
        let in_value = in_match_values.contains(&f.sym) && !f.ctor;
        let prefix = if in_value { String::new() } else { prefix(l, class, functions, methods, f) };
        let closure = f.closure.map(|_| plan(l, class, f, &prefix, &params, result));
        plans.push(closure.transpose()?);
    }
    super::lifted_calls::calls(l, (td, class), functions, methods)?;
    for ((f, method), plan) in functions.iter().zip(methods).zip(&plans) {
        match plan {
            Some(plan) => {
                let in_class = super::narrowed::created_in_class(class, functions, f);
                rewrite(l, (td, class), f, in_class, method, plan)?
            }
            None => leave_block(l, f),
        }
    }
    let (mut out, mut deferred) = (Vec::new(), Vec::new());
    for i in post_order(functions) {
        let f = &functions[i];
        let Tree::DefDef { tpt, rhs: Some(rhs), .. } = *l.tpd.tree(f.def) else { unreachable!("a function") };
        let map: FxHashMap<SymbolId, SymbolId> =
            f.captured.iter().copied().zip(methods[i].proxies.iter().copied()).collect();
        substitute(l, rhs, &map);
        retarget_returns(l, rhs, f.sym, methods[i].sym);
        let proxy_spans: Vec<Option<Span>> = f.captured.iter().map(|v| defined.get(v).copied()).collect();
        let lifted = def(l, f.def, (&methods[i], proxy_spans.clone()), tpt, rhs)?;
        super::owners::reown(l, lifted, f.sym, methods[i].sym);
        out.push(lifted);
        if let Some(adapted) = plans[i].as_ref().and_then(|p| p.adapted.as_ref()) {
            deferred.push((f.sym, f.captured.iter().copied().zip(adapted.proxies.iter().copied()).collect()));
            let closure = f.closure.unwrap_or(f.def);
            let def = super::adapted::adapted_def(l, closure, &methods[i], adapted, tpt);
            if l.backend == crate::Backend::Js {
                at_spans(l, def, &proxy_spans);
            }
            out.push(def);
        }
    }
    Ok((out, deferred))
}

/// Places the leading parameters of method definition `def` at `spans`, the others and those
/// of `None` at none, as erasure makes the parameters of an `$adapted` method.
fn at_spans(l: &mut Lower, def: TNodeId, spans: &[Option<Span>]) {
    let Tree::DefDef { paramss, .. } = *l.tpd.tree(def) else { return };
    let Some(&first) = l.tpd.clause_items(paramss).first() else { return };
    for (i, p) in l.tpd.items(first).to_vec().into_iter().enumerate() {
        l.tpd.get_mut(p).span = spans.get(i).copied().flatten().unwrap_or(Span::NONE);
    }
}

/// On Scala.js, the spans of the value definitions in `td`, which the proxies of the values
/// take (dotty's `coord = fv.coord`); empty on other backends.
fn definition_spans(l: &Lower, td: TNodeId) -> FxHashMap<SymbolId, Span> {
    match l.backend == crate::Backend::Js {
        true => super::local_proxies::val_def_spans(l, td),
        false => FxHashMap::default(),
    }
}

/// A private method `name` of `class`, static unless `this`, with proxies of `captured`, then
/// `params` by name and type; the proxies named as the values they stand for, until
/// `name_proxies`.
pub fn define(
    l: &mut Lower,
    class: SymbolId,
    name: &str,
    captured: &[SymbolId],
    params: &[(NameId, TypeId)],
    result: TypeId,
    this: bool,
) -> Method {
    let flags = Flags::default().with(PRIVATE);
    let flags = if this { flags } else { flags.with(STATIC) };
    let flags = if l.u.is_trait(class) { flags } else { flags.with(FINAL) };
    let sym = l.u.define(symbol(name, Kind::Def, class, flags));
    l.u.set_lifted(sym);
    let mut proxies = Vec::new();
    for &s in captured {
        let name = l.u.symbol(s).name.clone();
        let proxy = l.u.define(symbol(&name, Kind::Param, sym, Flags::default()));
        let info = l.u.info(s);
        l.u.set_info(proxy, info);
        proxies.push(proxy);
    }
    let mut typed: Vec<(NameId, TypeId)> =
        proxies.iter().map(|&p| (l.u.interned_name(p), l.u.info(p))).collect();
    typed.extend(params.iter().copied());
    let binder = l.u.fresh_binder();
    let info = l.u.intern_method(binder, &typed, result, false, false);
    l.u.set_info(sym, info);
    Method { sym, proxies, all_args: None }
}

/// Removes local method `f` from the block it is in.
fn leave_block(l: &mut Lower, f: &Function) {
    let Tree::Block { stats, expr } = *l.tpd.tree(f.block) else { unreachable!("a block") };
    let kept: Vec<TNodeId> = l.tpd.items(stats).iter().copied().filter(|&s| s != f.def).collect();
    let stats = l.tpd.list(&kept);
    l.tpd.get_mut(f.block).tree = Tree::Block { stats, expr };
}

/// The value parameters of method definition `def`.
fn params(l: &Lower, def: TNodeId) -> Vec<SymbolId> {
    let Tree::DefDef { paramss, .. } = *l.tpd.tree(def) else { return Vec::new() };
    let clauses = l.tpd.clause_items(paramss);
    let params = clauses.iter().flat_map(|&c| l.tpd.items(c));
    params.filter(|&&p| matches!(l.tpd.tree(p), Tree::ValDef { .. })).filter_map(|&p| l.tpd.sym(p)).collect()
}

/// Makes the references to the keys of `map` under `t`, outside class definitions, refer to their
/// values.
pub fn substitute(l: &mut Lower, t: TNodeId, map: &FxHashMap<SymbolId, SymbolId>) {
    let mut todo = vec![t];
    while let Some(t) = todo.pop() {
        if !matches!(l.tpd.tree(t), Tree::TypeDef { .. }) {
            todo.extend(children(l.tpd, t));
        }
        if let (Tree::Ident { .. }, Some(&proxy)) = (l.tpd.tree(t), l.tpd.sym(t).and_then(|s| map.get(&s))) {
            let name = l.u.symbol(proxy).name.clone();
            let name = l.term_name(&name);
            let tpe = type_ref(l.u, proxy);
            let node = l.tpd.get_mut(t);
            (node.tree, node.sym, node.tpe) = (Tree::Ident { name }, Some(proxy), Some(tpe));
        }
    }
}

/// Makes the returns from `function` under `t` return from `method`.
fn retarget_returns(l: &mut Lower, t: TNodeId, function: SymbolId, method: SymbolId) {
    for t in super::walk::subtrees(l.tpd, t) {
        if let Tree::Return { from, .. } = *l.tpd.tree(t)
            && l.tpd.sym(from) == Some(function)
        {
            let tpe = type_ref(l.u, method);
            (l.tpd.get_mut(from).sym, l.tpd.get_mut(from).tpe) = (Some(method), Some(tpe));
        }
    }
}

/// The definition of `method` from function definition `function`: its proxies, then its
/// parameters, or the array of them; on Scala.js each proxy at the span of `proxy_spans`, none
/// if `None`, and the array at none.
fn def(
    l: &mut Lower,
    function: TNodeId,
    (method, proxy_spans): (&Method, Vec<Option<Span>>),
    tpt: TNodeId,
    rhs: TNodeId,
) -> Result<TNodeId> {
    let span = l.tpd.span(function);
    let js = l.backend == crate::Backend::Js;
    let proxy_span = |i: usize| if js { proxy_spans[i].unwrap_or(Span::NONE) } else { span };
    let mut defs: Vec<TNodeId> =
        method.proxies.iter().enumerate().map(|(i, &p)| l.param_def(p, proxy_span(i))).collect();
    let Tree::DefDef { paramss, .. } = *l.tpd.tree(function) else { unreachable!("a function") };
    let originals: Vec<TNodeId> =
        l.tpd.clause_items(paramss).iter().flat_map(|&c| l.tpd.items(c).to_vec()).collect();
    let originals: Vec<TNodeId> =
        originals.into_iter().filter(|&p| matches!(l.tpd.tree(p), Tree::ValDef { .. })).collect();
    let rhs = match method.all_args {
        Some(all) => {
            defs.push(l.param_def(all, if js { Span::NONE } else { span }));
            super::bunched::unpacked(l, (method.sym, all), &originals, rhs)?
        }
        None => {
            defs.extend(originals);
            rhs
        }
    };
    Ok(l.method_def(method.sym, &defs, tpt, rhs, span))
}
