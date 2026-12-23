// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Constructors.scala
//! The class parameters of field initializers and class body statements, dotty's `Constructors`
//! `intoConstr`: references to their fields become references to the constructor's parameters;
//! a private parameter's field or private local value stays only where `markUsedPrivateSymbols`
//! retains it.

use super::getters::is_param_accessor;
use super::param_singletons;
use super::walk::{children, subtrees};
use crate::symbols::{has, is_effectively_final};
use crate::{Lower, Result};
use names::nme;
use rustc_hash::FxHashSet;
use tasty::tags::{LAZY, LOCAL, MUTABLE, PRIVATE, STATIC};
use tasty::{Kind, SymbolId};
use typer::tpd::{List, Mark, TNodeId, Tree};

/// Makes the references to the parameter fields of class definition `td` in its superclass call
/// refer to the constructor's parameters of their names. In its field initializers, statements
/// and trait arguments, but not in classes there, it does so for the fields that are not
/// variables, also for their singletons in the type tests of patterns, and makes references to
/// the private local values it does not retain plain ones.
/// Returns the parameter fields and private local values `retained` or `foreign` keeps.
pub fn transform(l: &mut Lower, td: TNodeId, foreign: &FxHashSet<SymbolId>) -> Result<FxHashSet<SymbolId>> {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    let Tree::Template { constr, parents, body, .. } = *l.tpd.tree(template) else {
        return Ok(FxHashSet::default());
    };
    if l.u.is_trait(class) {
        return Ok(FxHashSet::default());
    }
    let stats = l.tpd.items(body).to_vec();
    let values = droppable(l, &stats);
    let trait_args = super::trait_params::trait_args(l, parents);
    let mut retained = retained(l, class, &stats, &trait_args, &values);
    retained.extend(foreign.iter().filter(|&&s| l.u.symbol(s).owner == Some(class)));
    let dropped: Vec<SymbolId> = values.iter().map(|&(v, _)| v).filter(|v| !retained.contains(v)).collect();
    let params = constructor_params(l, constr);
    let mut roots = trait_args.clone();
    for stat in stats {
        let lazy = l.tpd.sym(stat).is_some_and(|s| has(l.u, s, LAZY));
        match *l.tpd.tree(stat) {
            Tree::DefDef { .. } | Tree::TypeDef { .. } | Tree::ValDef { rhs: None, .. } => {}
            Tree::ValDef { .. } if lazy => {}
            Tree::ValDef { rhs: Some(rhs), .. } => roots.push(rhs),
            _ => roots.push(stat),
        }
    }
    for root in roots {
        for t in super::explicit_outer::terms(l, root, false) {
            if let Tree::CaseDef { pat, .. } = *l.tpd.tree(t) {
                param_singletons::to_params(l, class, &params, pat);
            }
            if let Tree::Select { qualifier, .. } = *l.tpd.tree(t)
                && matches!(l.tpd.tree(qualifier), Tree::This { .. })
                && let Some(value) = l.tpd.sym(t).filter(|v| dropped.contains(v))
            {
                to_ident(l, t, value);
            }
            let Some(field) = field_ref(l, class, t).filter(|&f| !has(l.u, f, MUTABLE)) else { continue };
            if matches!(l.tpd.tree(t), Tree::Select { .. }) && !is_effectively_final(l.u, class, field) {
                continue;
            }
            to_param(l, &params, t, field);
        }
    }
    if let Some(superclass) = superclass_call(l, parents) {
        for t in subtrees(l.tpd, superclass) {
            if let Some(field) = field_ref(l, class, t) {
                to_param(l, &params, t, field);
            }
        }
    }
    Ok(retained)
}

/// Makes reference `t` to parameter field `field` refer to the constructor parameter of its name
/// among `params`.
fn to_param(l: &mut Lower, params: &[SymbolId], t: TNodeId, field: SymbolId) {
    if let Some(param) = param_of(l, params, field) {
        to_ident(l, t, param);
    }
}

/// Finds the constructor parameter among `params` of the name of parameter field `field`.
pub fn param_of(l: &Lower, params: &[SymbolId], field: SymbolId) -> Option<SymbolId> {
    let name = super::param_forwarding::param_name(l, field);
    params.iter().copied().find(|&p| l.u.symbol(p).name == name)
}

/// Finds the superclass call among the parents `parents` of a class, none if the first parent is
/// a trait.
fn superclass_call(l: &Lower, parents: List) -> Option<TNodeId> {
    let first = *l.tpd.items(parents).first()?;
    (!super::trait_params::calls_trait(l, first)).then_some(first)
}

/// Makes reference `t` an identifier of `sym`; a path made so stays a stable identifier pattern.
fn to_ident(l: &mut Lower, t: TNodeId, sym: SymbolId) {
    let path = matches!(l.tpd.tree(t), Tree::Select { .. });
    let ident = l.ident(sym, l.tpd.span(t));
    l.copy_node(t, ident);
    if path {
        l.tpd.mark(t, Mark::Backquoted);
    }
}

/// The value parameters of constructor `constr`.
pub fn constructor_params(l: &Lower, constr: TNodeId) -> Vec<SymbolId> {
    let Tree::DefDef { paramss, .. } = *l.tpd.tree(constr) else { return Vec::new() };
    l.tpd
        .clause_items(paramss)
        .iter()
        .flat_map(|&c| l.tpd.items(c))
        .filter(|&&p| matches!(l.tpd.tree(p), Tree::ValDef { .. }))
        .filter_map(|&p| l.tpd.sym(p))
        .collect()
}

/// The parameter field of class `class` that `t` refers to on `this`.
fn field_ref(l: &Lower, class: SymbolId, t: TNodeId) -> Option<SymbolId> {
    let field = match *l.tpd.tree(t) {
        Tree::Ident { .. } => l.tpd.sym(t),
        Tree::Select { qualifier, .. } if matches!(l.tpd.tree(qualifier), Tree::This { .. }) => l.tpd.sym(t),
        _ => None,
    };
    field.filter(|&s| l.u.symbol(s).owner == Some(class) && is_param_accessor(l, s))
}

/// The private local values of a class among `stats` that dotty's `Constructors` may make values
/// of the constructor, each with the index of its definition.
fn droppable(l: &Lower, stats: &[TNodeId]) -> Vec<(SymbolId, usize)> {
    let mut out = Vec::new();
    for (i, &stat) in stats.iter().enumerate() {
        let (Tree::ValDef { rhs: Some(_), .. }, Some(s)) = (l.tpd.tree(stat), l.tpd.sym(stat)) else {
            continue;
        };
        let private_local = has(l.u, s, PRIVATE) && has(l.u, s, LOCAL);
        let excluded =
            has(l.u, s, LAZY) || has(l.u, s, STATIC) || l.u.is_module(s) || is_param_accessor(l, s);
        if private_local && !excluded {
            out.push((s, i));
        }
    }
    out
}

/// The private parameter fields and local values of class `class` that `stats` refer to outside
/// the constructor, on another object, from a function the constructor cannot pass its
/// parameters, or, for a value, not after its definition (dotty's `markUsedPrivateSymbols`); a
/// singleton of a parameter field in a pattern's type test counts as a reference by name.
/// `trait_args` count as statements.
fn retained(
    l: &mut Lower,
    class: SymbolId,
    stats: &[TNodeId],
    trait_args: &[TNodeId],
    values: &[(SymbolId, usize)],
) -> FxHashSet<SymbolId> {
    let mut out = FxHashSet::default();
    let mut todo: Vec<(TNodeId, Option<SymbolId>, usize)> =
        stats.iter().enumerate().map(|(i, &s)| (s, None, i)).collect();
    todo.extend(trait_args.iter().map(|&a| (a, None, 0)));
    while let Some((t, method, at)) = todo.pop() {
        if l.tpd.is_type_tree(t) {
            continue;
        }
        let inner = match l.tpd.tree(t) {
            Tree::DefDef { .. } | Tree::TypeDef { .. } => l.tpd.sym(t),
            Tree::ValDef { .. } if l.tpd.sym(t).is_some_and(|s| has(l.u, s, LAZY)) => l.tpd.sym(t),
            _ => method,
        };
        let in_constructor = |l: &Lower, sym| {
            method.is_none_or(|m| {
                !l.u.is_module_class(class) && !has(l.u, sym, MUTABLE) && in_anonfun(l, class, m)
            })
        };
        if let Tree::CaseDef { pat, .. } = *l.tpd.tree(t) {
            let fields = param_singletons::find(l, class, pat).into_iter().map(|s| s.field);
            out.extend(fields.filter(|&f| !in_constructor(l, f)).collect::<Vec<_>>());
        }
        todo.extend(children(l.tpd, t).into_iter().map(|c| (c, inner, at)));
        let sym = match *l.tpd.tree(t) {
            Tree::Ident { .. } | Tree::Select { .. } => l.tpd.sym(t),
            _ => None,
        };
        let Some(sym) = sym.filter(|&s| l.u.symbol(s).owner == Some(class)) else { continue };
        let value = values.iter().find(|&&(v, _)| v == sym);
        if !is_param_accessor(l, sym) && value.is_none() {
            continue;
        }
        let on_this = matches!(l.tpd.tree(t), Tree::Ident { .. })
            || matches!(l.tpd.tree(t), Tree::Select { qualifier, .. } if matches!(l.tpd.tree(*qualifier), Tree::This { .. }));
        let in_constructor = on_this && in_constructor(l, sym);
        let seen = value.is_none_or(|&(_, defined)| defined < at);
        if !in_constructor || !seen || has(l.u, sym, MUTABLE) && value.is_none() {
            out.insert(sym);
        }
    }
    out
}

/// The private values of classes that the class definitions `classes` refer to outside their
/// owner, which `markUsedPrivateSymbols` retains; a reference in the superclass call of the
/// owner, as in a class of a super argument, is to the constructor's parameter.
pub fn foreign_refs(l: &Lower, classes: &[TNodeId]) -> FxHashSet<SymbolId> {
    let passed = super_call_refs(l, classes);
    let mut out = FxHashSet::default();
    for &td in classes {
        let class = l.tpd.sym(td);
        for t in super::explicit_outer::terms(l, td, false) {
            let (Tree::Ident { .. } | Tree::Select { .. }, Some(s)) = (l.tpd.tree(t), l.tpd.sym(t)) else {
                continue;
            };
            let owner = l.u.symbol(s).owner;
            let foreign = owner != class && owner.is_some_and(|o| l.u.is_class(o));
            if foreign && has(l.u, s, PRIVATE) && !passed.contains(&t) {
                out.insert(s);
            }
        }
    }
    out
}

/// Finds the references to parameter fields of the class definitions `classes` in their
/// superclass calls, which `transform` makes references to the constructor's parameters.
fn super_call_refs(l: &Lower, classes: &[TNodeId]) -> FxHashSet<TNodeId> {
    let mut out = FxHashSet::default();
    for &td in classes {
        let Some(class) = l.tpd.sym(td).filter(|&c| !l.u.is_trait(c)) else { continue };
        let Some(template) = l.tpd.class_template(td) else { continue };
        let Some(superclass) = superclass_call(l, template.parents) else { continue };
        out.extend(subtrees(l.tpd, superclass).into_iter().filter(|&t| field_ref(l, class, t).is_some()));
    }
    out
}

/// Whether method `m` is a lambda of the constructor of class `class` (dotty's `checkAnonFun`).
fn in_anonfun(l: &Lower, class: SymbolId, m: SymbolId) -> bool {
    if l.u.symbol(m).name != nme::ANON_FUN {
        return false;
    }
    let Some(owner) = l.u.symbol(m).owner else { return false };
    let o = l.u.symbol(owner);
    (o.owner == Some(class) && o.kind == Kind::Val && !has(l.u, owner, LAZY))
        || enclosing_method(l, owner).is_some_and(|e| in_anonfun(l, class, e))
}

/// The method `s` is in or is, none for a class's constructor.
fn enclosing_method(l: &Lower, s: SymbolId) -> Option<SymbolId> {
    match l.u.symbol(s).kind {
        Kind::Def => Some(s),
        Kind::Class | Kind::Package => None,
        _ => enclosing_method(l, l.u.symbol(s).owner?),
    }
}
