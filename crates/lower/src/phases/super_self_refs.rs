// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckNoSuperThis.scala
//! dotty's `CheckNoSuperThis`: refuses a self reference in the arguments of a class's superclass
//! constructor call or of a secondary constructor's call of another one, outside closures, by-name
//! arguments and hoisted arguments.

use super::getters::is_param_accessor;
use crate::{Lower, Result, unsupported};
use tasty::tags::STATIC;
use tasty::{SymbolId, Type};
use typer::tpd::{TNodeId, Tree};

/// The refusal of a self reference, which dotty reports as an error.
const SELF_REFERENCE: &str = "a self reference in a super constructor argument not declared by-name";

/// Refuses, for class definition `td` after `HoistSuperArgs`, `this` of the class, a reference
/// to one of its members (but a parameter or a static) or, for an object, to the object or its
/// members, in a superclass or constructor call argument, as `object S extends Base(S.x)`.
pub fn check(l: &mut Lower, td: TNodeId) -> Result<()> {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { return Ok(()) };
    let Tree::Template { parents, body, .. } = *l.tpd.tree(template) else { return Ok(()) };
    let mut calls: Vec<TNodeId> = l.tpd.items(parents).first().copied().into_iter().collect();
    for stat in l.tpd.items(body).to_vec() {
        let Tree::DefDef { rhs: Some(rhs), .. } = *l.tpd.tree(stat) else { continue };
        if l.tpd.sym(stat).is_some_and(|s| l.u.is_constructor(s))
            && let Tree::Block { stats, .. } = *l.tpd.tree(rhs)
        {
            calls.extend(l.tpd.items(stats).first().copied());
        }
    }
    let module = l.u.is_module_class(class).then(|| l.u.source_module(class)).flatten();
    for call in calls {
        for arg in call_args(l, call) {
            if let Some(t) = self_reference(l, arg, class, module) {
                return unsupported(l.tpd.span(t), SELF_REFERENCE);
            }
        }
    }
    Ok(())
}

/// The arguments of all clauses of constructor call `call`, also the definitions of arguments
/// lifted out of it, as named ones out of order.
fn call_args(l: &Lower, mut call: TNodeId) -> Vec<TNodeId> {
    let mut args = Vec::new();
    loop {
        match *l.tpd.tree(call) {
            Tree::Apply { fun, args: a } => {
                args.extend_from_slice(l.tpd.items(a));
                call = fun;
            }
            Tree::TypeApply { fun, .. } => call = fun,
            Tree::Block { stats, expr } => {
                args.extend_from_slice(l.tpd.items(stats));
                call = expr;
            }
            _ => return args,
        }
    }
}

/// The first self reference in `t` to `class` or its source `module`, outside definitions.
fn self_reference(l: &Lower, t: TNodeId, class: SymbolId, module: Option<SymbolId>) -> Option<TNodeId> {
    let mut stack = vec![t];
    while let Some(t) = stack.pop() {
        let sym = l.tpd.sym(t);
        let found = match *l.tpd.tree(t) {
            Tree::DefDef { .. } | Tree::TypeDef { .. } => continue,
            Tree::Select { .. } if sym.is_some_and(|s| is_static(l, s)) => continue,
            Tree::This { .. } => sym == Some(class),
            Tree::Ident { .. } => sym.is_some_and(|s| {
                Some(s) == module
                    || is_member(l, s, class)
                    || (!is_own_param(l, s, class) && on_self(l, t, class, module))
            }),
            Tree::Select { qualifier, .. } => {
                let of_module = module.is_some() && l.tpd.sym(qualifier) == module;
                sym.is_some_and(|s| {
                    Some(s) == module || (!is_static(l, s) && (of_module || on_self(l, t, class, module)))
                })
            }
            _ => false,
        };
        if found {
            return Some(t);
        }
        let start = stack.len();
        l.tpd.extend_traversed(t, &mut stack);
        stack[start..].reverse();
    }
    None
}

/// Whether `s` is a term member of `class` that its `this` prefixes: not a parameter, a static
/// or the class's constructor.
fn is_member(l: &Lower, s: SymbolId, class: SymbolId) -> bool {
    let sym = l.u.symbol(s);
    sym.owner == Some(class)
        && sym.kind.is_term()
        && !is_param_accessor(l, s)
        && !is_static(l, s)
        && !l.u.is_constructor(s)
}

/// Whether `s` is a parameter of `class` itself, which a constructor call's argument names.
fn is_own_param(l: &Lower, s: SymbolId, class: SymbolId) -> bool {
    l.u.symbol(s).owner == Some(class) && is_param_accessor(l, s)
}

/// Whether reference `t` has the `this` of `class` or its source `module` as its prefix, as an
/// inherited member does.
fn on_self(l: &Lower, t: TNodeId, class: SymbolId, module: Option<SymbolId>) -> bool {
    let Some(tpe) = l.tpd.get(t).tpe else { return false };
    let pre = match *l.u.ty(tpe) {
        Type::Sym(Some(p), s) if l.u.symbol(s).kind.is_term() => p,
        Type::TermRef(p, _) => p,
        _ => return false,
    };
    match *l.u.ty(pre) {
        Type::This(c) => l.u.sym_of(c) == Some(class),
        _ => module.is_some() && l.u.sym_of(pre) == module,
    }
}

fn is_static(l: &Lower, s: SymbolId) -> bool {
    l.u.symbol(s).flags.has(STATIC)
}
