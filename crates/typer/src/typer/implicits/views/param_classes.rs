// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Rejecting a conversion method by the class of its parameter before it is referenced (dotty's
//! `viewCandidateKind` for a method, `relaxed_<:<` of the argument and the parameter).

use super::super::super::Typer;
use super::super::super::widening::widens;
use super::super::candidates::Candidate;
use super::super::prefilter::{nominal, related};
use tasty::{Binding, MAX_STEPS, SymbolId, Type, TypeId};

/// Tells whether conversion method `c` cannot take a tree of type `arg`: its one explicit
/// parameter is of a class that the class of `arg` neither derives from nor widens to, as
/// `intWrapper(x: Int)` for a `String`. Classes whose types conform otherwise (`Any`, `Null`,
/// `Singleton` …), types other than a class type (type parameters, opaque, union, `this`) and
/// classes still being completed never reject. Memoized per candidate and argument type in
/// `ImplicitMemos::view_params`.
pub fn takes_other_class(t: &mut Typer<'_>, c: Candidate, arg: TypeId) -> bool {
    if let Some(&other) = t.implicit_memos.view_params.get(&(c.sym, arg)) {
        return other;
    }
    let other = match (arg_class(t, arg), param_class(t, c.sym)) {
        (Some(a), Some(p)) => !related(t.u, a, p) && !widens(&t.u.full_name(a), &t.u.full_name(p)),
        _ => false,
    };
    t.implicit_memos.view_params.insert((c.sym, arg), other);
    other
}

/// The class of `arg` with singleton types widened, unless a `this` type is reached.
fn arg_class(t: &mut Typer<'_>, mut arg: TypeId) -> Option<SymbolId> {
    for _ in 0..MAX_STEPS {
        if matches!(t.u.ty(arg), Type::This(_)) {
            return None;
        }
        let Some(next) = t.u.widen_once(arg) else { return nominal(t, arg).map(|(c, _)| c) };
        arg = next;
    }
    None
}

/// The class of the one explicit parameter of method `sym`, its type parameters left out.
fn param_class(t: &mut Typer<'_>, sym: SymbolId) -> Option<SymbolId> {
    let info = t.u.info(sym);
    let info = t.u.poly(info).map_or(info, |p| p.result);
    let Binding { params, implicit: false, .. } = t.u.method(info)? else { return None };
    let [(_, param)] = params[..] else { return None };
    let param = t.u.by_name(param).unwrap_or(param);
    nominal(t, param).map(|(c, _)| c)
}
