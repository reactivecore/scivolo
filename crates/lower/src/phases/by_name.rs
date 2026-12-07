// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ElimByName.scala
//   compiler/src/dotty/tools/dotc/transform/PatternMatcher.scala
//! dotty's `ElimByName`: `f(e)` for `f(x: => T)` becomes
//! `f({ def $anonfun(): T = e; closure($anonfun) })`, the closure owned by the definition the
//! call is in, unless `e` is itself a by-name parameter, passed on as is; any other reference to
//! a by-name parameter `x` becomes `x.apply()`.

use super::adapt::from_start;
use super::getters::is_param_accessor;
use super::walk::{subtrees, walk_class};
use crate::Lower;
use crate::definitions::symbol;
use names::nme;
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use tasty::tags::SYNTHETIC;
use tasty::{Flags, Kind, SymbolId, Type};
use typer::tpd::{TNodeId, Tree, Walk};

/// The class of the type of a by-name argument made a closure (dotty's `ByNameFunction`).
const CONTEXT_FUNCTION0: &str = "scala.ContextFunction0";

/// Rewrites the by-name arguments and references in class definition `td`.
pub fn transform(l: &mut Lower, td: TNodeId) {
    let mut passed = FxHashSet::default();
    walk_class(l, td, &mut |l, t, owner| {
        rewrite_args(l, t, owner, &mut passed);
        if by_name_ref(l, t) && !passed.contains(&t) {
            apply_reference(l, t);
            return Walk::Skip;
        }
        Walk::Children
    });
}

/// Rewrites the by-name arguments of `t`, if a call, in `owner`; records in `passed` the
/// references to by-name parameters passed on as is.
fn rewrite_args(l: &mut Lower, t: TNodeId, owner: SymbolId, passed: &mut FxHashSet<TNodeId>) {
    let Tree::Apply { fun, args } = *l.tpd.tree(t) else { return };
    let old = l.tpd.items(args).to_vec();
    let (formals, instantiated) = formals(l, fun);
    let new: Vec<TNodeId> = old
        .iter()
        .enumerate()
        .map(|(i, &a)| match formals.get(i).and_then(|&f| l.u.by_name(f)) {
            Some(_) if by_name_ref(l, l.tpd.strip_typed(a)) => {
                let a = l.tpd.strip_typed(a);
                passed.insert(a);
                a
            }
            Some(result) => {
                let result = if instantiated { result } else { l.tpd.tpe(a) };
                closure(l, a, owner, result)
            }
            None => a,
        })
        .collect();
    if new != old {
        let args = l.tpd.list(&new);
        l.tpd.get_mut(t).tree = Tree::Apply { fun, args };
    }
}

/// The widened type of argument `arg`: `() ?=> T` for a closure made of a by-name argument of
/// type `T` (dotty's `ByNameFunction`).
pub fn argument_type(l: &mut Lower, arg: TNodeId) -> tasty::TypeId {
    let tpe = l.u.widen(l.tpd.tpe(arg));
    let Some((_, &[result])) = l.u.applied(tpe).filter(|_| l.by_name_closures.contains(&arg)) else {
        return tpe;
    };
    let function = l.u.class_ref(CONTEXT_FUNCTION0);
    l.u.intern_applied(function, &[result])
}

/// Whether `s` is a by-name parameter, of a method or a class (dotty's `exprBecomesFunction`).
pub fn is_by_name_param(l: &mut Lower, s: SymbolId) -> bool {
    let param =
        l.u.symbol(s).kind == Kind::Param || l.u.symbol(s).kind == Kind::Val && is_param_accessor(l, s);
    let info = l.u.info(s);
    param && l.u.by_name(info).is_some()
}

/// `T` if `tpe` is a reference whose underlying type is `=> T`, else `tpe` (`PatternMatcher`'s
/// match type).
pub fn by_name_result(l: &mut Lower, tpe: tasty::TypeId) -> tasty::TypeId {
    let mut t = tpe;
    while matches!(l.u.ty(t), Type::Sym(..) | Type::TermRef(..))
        && let Some(next) = l.u.widen_once(t)
    {
        t = next;
    }
    l.u.by_name(t).unwrap_or(tpe)
}

/// Whether `t` refers to a by-name parameter.
fn by_name_ref(l: &mut Lower, t: TNodeId) -> bool {
    let (Tree::Ident { .. } | Tree::Select { .. }, Some(s)) = (l.tpd.tree(t), l.tpd.sym(t)) else {
        return false;
    };
    is_by_name_param(l, s)
}

/// Makes reference `t` to by-name parameter `x: => T` the call `x.apply()` of type `T`.
fn apply_reference(l: &mut Lower, t: TNodeId) {
    let x = l.tpd.sym(t).expect("a by-name parameter");
    let span = l.tpd.span(t);
    let info = l.u.info(x);
    let Some(result) = l.u.by_name(info) else { unreachable!("a by-name type") };
    let n = l.tpd.get(t);
    let (tree, tpe) = (n.tree.clone(), n.tpe);
    let qual = l.tpd.node(tree, span, tpe, Some(x));
    let function = l.u.class_ref(tasty::defn::FUNCTION0);
    let class = l.u.class_symbol(function).expect("`Function0`");
    let apply = l.u.decls_named(class, nme::APPLY);
    let apply = apply.into_iter().next().expect("`Function0.apply`");
    let fun = l.select(qual, apply, Span::NONE);
    let call = l.apply(fun, &[], result, Span::NONE);
    let call = l.with_span(call, span);
    l.copy_node(t, call);
}

/// The parameter types of the clause the arguments of a call of `fun` are for, and whether they
/// are as the call instantiates them rather than as the method declares them.
fn formals(l: &mut Lower, mut fun: TNodeId) -> (Vec<tasty::TypeId>, bool) {
    let direct = l.u.widen(l.tpd.tpe(fun));
    if let Some(m) = l.u.method(direct) {
        return (m.param_types(), true);
    }
    let mut clause = 0;
    let method = loop {
        match *l.tpd.tree(fun) {
            Tree::Apply { fun: f, .. } => (fun, clause) = (f, clause + 1),
            Tree::TypeApply { fun: f, .. } => fun = f,
            _ => break l.tpd.tpe(fun),
        }
    };
    let mut t = l.u.widen(method);
    loop {
        match *l.u.ty(t) {
            Type::Poly { result, .. } => t = result,
            Type::Method { result, .. } if clause > 0 => (t, clause) = (result, clause - 1),
            Type::Method { params, .. } => {
                return (l.u.params_of(params).iter().map(|&(_, p)| p).collect(), false);
            }
            _ => return (Vec::new(), false),
        }
    }
}

/// `{ def $anonfun(): T = arg; closure($anonfun) }` of type `() => T`, `T` the widened `formal`,
/// its target type explicit as dotty's `ByNameFunction`.
fn closure(l: &mut Lower, arg: TNodeId, owner: SymbolId, formal: tasty::TypeId) -> TNodeId {
    let span = super::drop_inlined::span_before_erasure(l, arg);
    let result = l.u.widen(formal);
    let flags = Flags::default().with(SYNTHETIC);
    let owner = l.lazies.members.get(&owner).map_or(owner, |m| m.init);
    let anon = l.u.define(symbol(nme::ANON_FUN, Kind::Def, owner, flags));
    let binder = l.u.fresh_binder();
    let info = l.u.intern_method(binder, &[], result, false, false);
    l.u.set_info(anon, info);
    let defined: Vec<SymbolId> = subtrees(l.tpd, arg)
        .into_iter()
        .filter(|&s| {
            matches!(
                l.tpd.tree(s),
                Tree::ValDef { .. }
                    | Tree::DefDef { .. }
                    | Tree::TypeDef { .. }
                    | Tree::Bind { .. }
                    | Tree::Labeled { .. }
            )
        })
        .filter_map(|s| l.tpd.sym(s))
        .collect();
    for &sym in &defined {
        if l.u.symbol(sym).owner.is_none_or(|o| !defined.contains(&o)) {
            l.u.set_owner(sym, anon);
        }
    }
    let tpt = l.type_tree(result, span.start_pos());
    let def_span = super::drop_inlined::own_span(l, arg);
    if span.is_inlined_call() {
        l.inlined.at.insert(anon, span.without_inlined_call().start());
    }
    let def = l.method_def(anon, &[], tpt, arg, from_start(def_span));
    let function = l.u.class_ref(tasty::defn::FUNCTION0);
    let function = l.u.intern_applied(function, &[result]);
    let meth = l.ident(anon, span);
    let env = l.tpd.list(&[]);
    let target = Some(l.type_tree(function, Span::NONE));
    let closure = l.tpd.node(Tree::Closure { env, meth, tpt: target }, span.end_pos(), Some(function), None);
    if def_span.is_in_other_source() {
        l.inlined.own.insert(closure, def_span.end_pos());
    }
    let block = l.block(&[def], closure, span);
    l.by_name_closures.insert(block);
    block
}
