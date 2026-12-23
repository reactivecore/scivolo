// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Constructors.scala
//! The singletons of class parameters in the type tests of patterns, as `p` in
//! `case _: (p.type | String)`, which `Erasure` makes comparisons with `p`.

use super::getters::is_param_accessor;
use super::initializers::param_of;
use super::walk::subtrees;
use crate::Lower;
use crate::symbols::has;
use tasty::tags::MUTABLE;
use tasty::{SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree};

/// A singleton of a parameter field in the type of a type tree of a pattern.
pub struct ParamSingleton {
    pub tpt: TNodeId,
    /// The singleton type, dealiased.
    pub singleton: TypeId,
    pub field: SymbolId,
}

/// Finds the singletons of parameter fields of class `class` on `this` in the types of the type
/// trees of pattern `pat`, alone or in a union or intersection.
pub fn find(l: &mut Lower, class: SymbolId, pat: TNodeId) -> Vec<ParamSingleton> {
    let mut out = Vec::new();
    let mut types: Vec<(TNodeId, TypeId)> = subtrees(l.tpd, pat)
        .into_iter()
        .filter(|&t| l.tpd.is_type_tree(t))
        .filter_map(|t| Some((t, l.tpd.get(t).tpe?)))
        .collect();
    while let Some((tpt, tp)) = types.pop() {
        let singleton = l.u.dealias(tp);
        let field = match *l.u.ty(singleton) {
            Type::Or(a, b, _) | Type::And(a, b) => {
                types.extend([(tpt, a), (tpt, b)]);
                continue;
            }
            Type::Sym(Some(p), s) if matches!(l.u.ty(p), Type::This(_)) => Some(s),
            Type::TermRef(p, name) if matches!(l.u.ty(p), Type::This(_)) => l.u.resolve(p, name, false),
            _ => None,
        };
        let on_class = |s: &SymbolId| l.u.symbol(*s).owner == Some(class) && is_param_accessor(l, *s);
        out.extend(field.filter(on_class).map(|field| ParamSingleton { tpt, singleton, field }));
    }
    out
}

/// Makes the singletons of parameter fields of class `class` that are not variables in the types
/// of the type trees of pattern `pat` singletons of the constructor parameters among `params` of
/// their names, also the path a written singleton type `p.type` refers to, as dotty's
/// `intoConstr` does with the comparisons `Erasure` makes of them.
pub fn to_params(l: &mut Lower, class: SymbolId, params: &[SymbolId], pat: TNodeId) {
    for s in find(l, class, pat) {
        let Some(param) = param_of(l, params, s.field).filter(|_| !has(l.u, s.field, MUTABLE)) else {
            continue;
        };
        let to = l.u.intern_type(Type::Sym(None, param));
        let tp = l.tpd.tpe(s.tpt);
        let mapped = l.u.map_type(tp, &mut |u, x| (u.dealias(x) == s.singleton).then_some(to));
        l.tpd.get_mut(s.tpt).tpe = Some(mapped);
        if let Tree::SingletonTypeTree { reference } = *l.tpd.tree(s.tpt)
            && mapped == to
        {
            let ident = l.ident(param, l.tpd.span(reference));
            l.copy_node(reference, ident);
        }
    }
}
