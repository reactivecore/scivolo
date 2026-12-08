// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//   compiler/src/dotty/tools/backend/sjs/JSDefinitions.scala

use crate::{Known, Lower};
use syntax::ast::constant::Constant;
use tasty::{Erased, Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// The class of the values of `scala.Enumeration`, whose constructors without a name need
/// reflection.
const ENUMERATION_VAL: &str = "scala.Enumeration.Val";

/// A call of `Enumeration.Value` or of a constructor of `Enumeration.Val` (dotty's
/// `isValueMethod` and `isValCtor`), with a name parameter or not.
#[derive(Clone, Copy, PartialEq)]
struct Naming {
    value: bool,
    named: bool,
}

/// Warns of the calls of unit `root` of `Enumeration.Value` and of the constructors of
/// `Enumeration.Val` that need reflection on Scala.js: one without a name, but `Value` or
/// `Value(i)` as the whole right-hand side of a value of its Enumeration, which gets its name;
/// one with a `null` name. A tree in a warned one is not warned of, as dotty shows one warning
/// per position.
pub fn check(l: &mut Lower, root: TNodeId) {
    let mut stack = vec![root];
    while let Some(t) = stack.pop() {
        if let Some(message) = warning(l, t) {
            let at = l.tpd.span(t);
            l.warnings.warning_at(at.start(), at.end(), at.point(), message);
            continue;
        }
        let named = named_rhs(l, t);
        let children: Vec<TNodeId> = crate::phases::walk::children(l.tpd, t).into_iter().collect();
        stack.extend(children.into_iter().rev().filter(|&c| Some(c) != named));
    }
}

/// Determines dotty's warning on `t`, a reference to or call of `Value` or a `Val` constructor.
fn warning(l: &mut Lower, t: TNodeId) -> Option<&'static str> {
    let (m, last_arg) = match *l.tpd.tree(t) {
        Tree::Ident { .. } | Tree::Select { .. } => (l.tpd.sym(t)?, None),
        Tree::Apply { args, .. } => (l.tpd.sym(l.tpd.meth_part(t))?, l.tpd.items(args).last().copied()),
        _ => return None,
    };
    let applied = matches!(l.tpd.tree(t), Tree::Apply { .. });
    let null = last_arg.is_some_and(|a| matches!(l.tpd.tree(a), Tree::Literal { value: Constant::Null }));
    match naming(l, m)? {
        Naming { value: true, named: false } => Some(
            "Could not transform call to scala.Enumeration.Value.\nThe resulting program is unlikely to function properly as this operation requires reflection.",
        ),
        Naming { value: true, named: true } if null => Some(
            "Passing null as name to scala.Enumeration.Value requires reflection at run-time.\nThe resulting program is unlikely to function properly.",
        ),
        Naming { value: false, named: false } if applied => Some(
            "Calls to the non-string constructors of scala.Enumeration.Val require reflection at run-time.\nThe resulting program is unlikely to function properly.",
        ),
        Naming { value: false, named: true } if null => Some(
            "Passing null as name to a constructor of scala.Enumeration.Val requires reflection at run-time.\nThe resulting program is unlikely to function properly.",
        ),
        _ => None,
    }
}

/// Classifies `m` as `Enumeration.Value` or a constructor of `Enumeration.Val` by its parameters:
/// none or an `Int`, else also a name.
fn naming(l: &mut Lower, m: SymbolId) -> Option<Naming> {
    let s = l.u.symbol(m);
    let owner = s.owner?;
    let value = s.kind == Kind::Def && s.name == "Value" && l.is_known(owner, Known::Enumeration);
    let val = l.u.is_constructor(m) && l.u.full_name(owner) == ENUMERATION_VAL;
    if !value && !val {
        return None;
    }
    let params = l.u.erased_method(m).0;
    let named = params.last().is_some_and(|p| *p != Erased::Prim(&tasty::defn::PrimitiveClass::INT));
    Some(Naming { value, named })
}

/// Finds the right-hand side of `t` if `t` is a value of a class extending `Enumeration` defined
/// by `Value` or `Value(i)`, which `enumerations` names.
fn named_rhs(l: &mut Lower, t: TNodeId) -> Option<TNodeId> {
    let Tree::ValDef { rhs: Some(rhs), .. } = *l.tpd.tree(t) else { return None };
    let owner = l.u.symbol(l.tpd.sym(t)?).owner.filter(|&o| l.u.is_class(o))?;
    let enumeration = l.u.linearization(owner).into_iter().any(|b| l.is_known(b, Known::Enumeration));
    let m = match l.tpd.tree(rhs) {
        Tree::Apply { .. } => l.tpd.sym(l.tpd.meth_part(rhs))?,
        _ => l.tpd.sym(rhs)?,
    };
    (enumeration && naming(l, m) == Some(Naming { value: true, named: false })).then_some(rhs)
}
