// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//! Method bodies too trivial to use the parameters (dotty's `isUnconsuming`).

use super::prefixes::class_of;
use crate::Typer;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::flags as f;
use tasty::defn::PREDEF_CLASS;
use tasty::{SymbolId, Type, TypeId};

/// The method whose body leaves the parameters of a method unchecked.
const UNDEFINED: &str = "???";

/// Whether `rhs` is `???`.
pub fn is_undefined(typer: &Typer, rhs: TNodeId) -> bool {
    let sym = typer.tpd.sym(rhs);
    sym.is_some_and(|s| typer.u.symbol(s).name == UNDEFINED && is_predef(typer, typer.u.symbol(s).owner))
}

/// Whether `owner` is `scala.Predef`'s class.
fn is_predef(typer: &Typer, owner: Option<SymbolId>) -> bool {
    owner.is_some_and(|o| typer.u.full_name(o) == PREDEF_CLASS)
}

/// Whether method body `rhs` is too trivial to use the parameters: `???`, of type `Nothing`, a
/// literal or constant, an object, `{}`, `this`, a class parameter, or such a body of a context
/// function (dotty's `isUnconsuming`).
pub fn is_unconsuming(typer: &mut Typer, rhs: TNodeId) -> bool {
    let node = typer.tpd.get(rhs);
    let (tpe, sym) = (node.tpe, node.sym);
    if is_undefined(typer, rhs) || tpe.is_some_and(|t| is_nothing_or_constant(typer, t)) {
        return true;
    }
    if sym.is_some_and(|s| is_object_reference(typer, s)) {
        return true;
    }
    match *typer.tpd.tree(rhs) {
        T::Literal { .. } | T::This { .. } => true,
        T::Ident { .. } => sym.is_some_and(|s| typer.syms.flags_of(s).is(f::PARAM_ACCESSOR)),
        T::Typed { expr, .. } => is_unconsuming(typer, expr),
        T::Block { stats, expr } => match *typer.tpd.items(stats) {
            [] => matches!(typer.tpd.tree(expr), T::Literal { .. }),
            [dd] => is_context_closure(typer, dd, expr),
            _ => false,
        },
        _ => false,
    }
}

/// Whether `s` is an object or a value of an object's singleton type, as `Nil`.
fn is_object_reference(typer: &mut Typer, s: SymbolId) -> bool {
    if typer.u.is_module(s) {
        return true;
    }
    if !typer.u.symbol(s).is_term() {
        return false;
    }
    let info = typer.u.info(s);
    if typer.u.method(info).is_some_and(|m| !m.params.is_empty()) {
        return false;
    }
    let result = typer.final_result(info);
    if let Type::TermRef(..) = typer.u.ty(result)
        && let Some(target) = typer.u.resolve_ref(result)
    {
        return typer.u.is_module(target);
    }
    let class = class_of(typer, result);
    class.is_some_and(|c| typer.u.is_module_class(c))
}

/// Whether `dd` and `closure` are a context function of one parameter whose body is unconsuming.
fn is_context_closure(typer: &mut Typer, dd: TNodeId, closure: TNodeId) -> bool {
    let T::DefDef { paramss, rhs: Some(body), .. } = *typer.tpd.tree(dd) else { return false };
    if !matches!(typer.tpd.tree(closure), T::Closure { .. }) {
        return false;
    }
    let clauses = typer.tpd.clause_items(paramss).to_vec();
    let [clause] = clauses[..] else { return false };
    let [param] = *typer.tpd.items(clause) else { return false };
    let given = typer.tpd.sym(param).is_some_and(|p| typer.syms.flags_of(p).is(f::GIVEN));
    given && is_unconsuming(typer, body)
}

/// Whether `t` is `Nothing`, a constant type or an object's singleton type.
fn is_nothing_or_constant(typer: &mut Typer, t: TypeId) -> bool {
    let class = typer.u.class_symbol(t);
    if class == Some(typer.u.defn().nothing) || class.is_some_and(|c| typer.u.is_module_class(c)) {
        return true;
    }
    match *typer.u.ty(t) {
        Type::Constant(..) | Type::Str(_) => true,
        Type::Sym(_, s) => is_object_reference(typer, s) || is_nothing_reference(typer, s),
        _ => false,
    }
}

/// Whether `s` is a value or a method without parameters of type `Nothing`, as `def extern: Nothing`.
fn is_nothing_reference(typer: &mut Typer, s: SymbolId) -> bool {
    if !typer.u.symbol(s).is_term() {
        return false;
    }
    let info = typer.u.info(s);
    if typer.u.method(info).is_some_and(|m| !m.params.is_empty()) {
        return false;
    }
    let result = typer.final_result(info);
    typer.u.class_symbol(result) == Some(typer.u.defn().nothing)
}
