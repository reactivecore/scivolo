// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Dependencies.scala
//! What lifted functions capture (dotty's `Dependencies`): the local values free in them or in the
//! functions they call, in the order dotty records them, and whether they need `this`.

use super::lambda_lift::Function;
use super::lift_names::Pending;
use super::local_lift::Captured;
use super::narrowed::{encloses, enclosing_instance, narrow_logic_owner, narrow_to};
use super::walk::{children, is_type_tree};
use crate::symbols::{has, is_static};
use crate::{Lower, Result, unsupported};
use rustc_hash::FxHashMap;
use tasty::tags::MUTABLE;
use tasty::{Kind, SymbolId, Type, TypeId};
use typer::tpd::{Mark, TNodeId, Tree};

/// A step of the walk: a tree, or the definition of a lifted local class, with the values it uses.
enum Step<'p> {
    Tree(TNodeId),
    Class(&'p [SymbolId]),
}

/// What a function calls: another function, or a local class's constructor it passes a value.
#[derive(PartialEq)]
enum Callee {
    Function(usize),
    Value(SymbolId),
}

/// A function of a class lifted before: the values it captures, the class it is an instance
/// method of, if any.
pub struct Lifted {
    pub captured: Vec<SymbolId>,
    pub home: Option<SymbolId>,
}

/// Sets the captured values and `this` of `functions` of `class`, whose methods have the bodies
/// `roots`, local classes lifted into `class` if `in_class`, those of `pending` using values where
/// they were defined and passed them where created, in the constructor of `class` the parameters
/// standing for them if it has those. A function calling one of `lifted_before`,
/// the local functions of enclosing classes, goes where that one goes if deeper (dotty's
/// `computeLogicOwners`); it takes the constructor parameters standing for the values that one
/// captures if it is in the constructor, else reads them from fields of `class` and needs `this`
/// (dotty's `narrowLogicOwner` of `markFree`).
pub fn dependencies(
    l: &mut Lower,
    functions: &mut [Function],
    class: SymbolId,
    roots: &[TNodeId],
    (in_class, pending): (bool, &Pending),
    lifted_before: &FxHashMap<SymbolId, Lifted>,
) -> Result<()> {
    let defs: FxHashMap<TNodeId, usize> = functions.iter().enumerate().map(|(i, f)| (f.def, i)).collect();
    let mut called = Vec::<(usize, Vec<Callee>)>::new();
    let mut todo: Vec<(Step, Option<usize>)> = roots.iter().rev().map(|&r| (Step::Tree(r), None)).collect();
    while let Some((step, enclosure)) = todo.pop() {
        let t = match step {
            Step::Tree(t) => t,
            Step::Class(values) => {
                if let Some(i) = enclosure {
                    for &s in values {
                        let in_ctor = ctor_params(l, &functions[i], class, &[s]);
                        let field = Captured { holder: class, value: s };
                        if in_ctor.is_none() && l.lifted.captured_fields.contains_key(&field) {
                            continue;
                        }
                        let s = in_ctor.and_then(|p| p.first().copied()).unwrap_or(s);
                        mark_free(l, functions, s, i);
                    }
                }
                continue;
            }
        };
        let enclosure = defs.get(&t).copied().or(enclosure);
        let skipped = matches!(l.tpd.tree(t), Tree::TypeDef { .. })
            || is_type_tree(l, t)
            || l.tpd.has_mark(t, Mark::DroppedOperand);
        if skipped {
            continue;
        }
        todo.extend(steps(l, t, pending).into_iter().rev().map(|s| (s, enclosure)));
        let Some(i) = enclosure else { continue };
        match (l.tpd.tree(t), l.tpd.sym(t)) {
            (Tree::This { .. }, s) => narrow_to(l, class, &mut functions[i], s),
            (&Tree::New { tpt }, _)
                if l.u.sym_of(l.tpd.tpe(tpt)).is_some_and(|c| l.lifted.local_classes.contains_key(&c)) =>
            {
                functions[i].this |= in_class
            }
            (&Tree::New { tpt }, _) => {
                let created = l.u.class_symbol(l.tpd.tpe(tpt));
                match created.and_then(|c| l.u.symbol(c).owner) {
                    Some(o) if o == class => functions[i].this = true,
                    Some(o)
                        if enclosing_instance(l, class, o)
                            || l.u.is_static_module(o) && encloses(l, o, class) =>
                    {
                        _ = narrow_logic_owner(l, &mut functions[i], o)
                    }
                    _ => {}
                }
            }
            (Tree::Ident { .. }, Some(s)) if pending.passed.contains(&t) => {
                add_call(&mut called, i, Callee::Value(s))
            }
            (Tree::Ident { .. }, Some(s)) => {
                if let Some(j) = functions.iter().position(|f| f.sym == s) {
                    add_call(&mut called, i, Callee::Function(j));
                    continue;
                }
                if let Some(callee) = lifted_before.get(&s) {
                    match ctor_params(l, &functions[i], class, &callee.captured) {
                        Some(params) => {
                            params.into_iter().for_each(|p| add_call(&mut called, i, Callee::Value(p)))
                        }
                        None => functions[i].this |= !callee.captured.is_empty(),
                    }
                    if let Some(home) = callee.home {
                        _ = narrow_logic_owner(l, &mut functions[i], home);
                    }
                    continue;
                }
                let owner = l.u.symbol(s).owner;
                let member = owner.is_some_and(|o| l.u.is_class(o));
                let implicit_this = member && implicit_this(l, l.tpd.get(t).tpe) == Some(class);
                let static_object =
                    l.u.is_static_module(class) && !l.lifted.local_classes.contains_key(&class);
                functions[i].this |= (owner == Some(class) || implicit_this) && !static_object;
                let local = matches!(l.u.symbol(s).kind, Kind::Val | Kind::Param)
                    && owner.is_some_and(|o| matches!(l.u.symbol(o).kind, Kind::Def | Kind::Val));
                if local
                    && mark_free(l, functions, s, i)
                    && has(l.u, s, MUTABLE)
                    && !l.tail_vars.by_value.contains(&s)
                {
                    return unsupported(l.tpd.span(t), "local methods capturing variables");
                }
            }
            _ => {}
        }
    }
    loop {
        let mut changed = false;
        for (caller, callees) in &called {
            for callee in callees {
                let captured = match *callee {
                    Callee::Function(j) => {
                        changed |= functions[j].this && !functions[*caller].this;
                        functions[*caller].this |= functions[j].this;
                        if let Some(c) = functions[j].into {
                            changed |= narrow_logic_owner(l, &mut functions[*caller], c);
                        }
                        functions[j].captured.clone()
                    }
                    Callee::Value(s) => vec![s],
                };
                for s in captured {
                    changed |= mark_free(l, functions, s, *caller);
                }
            }
        }
        if !changed {
            break;
        }
    }
    if let Some(d) = &pending.deps {
        functions.iter_mut().for_each(|f| d.sort(f.sym, &mut f.captured));
    }
    Ok(())
}

/// The children of `t`, with the definitions of the local classes lifted out of it, if a block.
fn steps<'p>(l: &Lower, t: TNodeId, pending: &'p Pending) -> Vec<Step<'p>> {
    let mut steps: Vec<Step> = children(l.tpd, t).into_iter().map(Step::Tree).collect();
    let mut lifted: Vec<_> = pending.definitions.get(&t).into_iter().flatten().rev().collect();
    lifted.sort_by_key(|d| std::cmp::Reverse(d.0));
    for (index, values) in lifted {
        steps.insert(*index, Step::Class(values));
    }
    steps
}

/// The class whose `this` the prefix of reference type `tpe` starts with, through non-static
/// members, a lifted local class counting as not static (dotty's `captureImplicitThis`).
fn implicit_this(l: &Lower, tpe: Option<TypeId>) -> Option<SymbolId> {
    match *l.u.ty(tpe?) {
        Type::Sym(prefix, s) if l.u.symbol(s).kind.is_term() && !is_static(l.u, s) => {
            implicit_this(l, prefix)
        }
        Type::This(c) => {
            l.u.sym_of(c).filter(|&c| !l.u.is_static_owner(c) || l.lifted.local_classes.contains_key(&c))
        }
        _ => None,
    }
}

/// The constructor parameters of lifted local class `class` standing for `values`, if `f` is in
/// its constructor and it has one for each (dotty's `nestedInConstructor` of `markFree`).
fn ctor_params(l: &Lower, f: &Function, class: SymbolId, values: &[SymbolId]) -> Option<Vec<SymbolId>> {
    f.ctor.then_some(())?;
    values
        .iter()
        .map(|&v| l.lifted.captured_params.get(&Captured { holder: class, value: v }).copied())
        .collect()
}

/// Records that function `caller` calls `callee`.
fn add_call(called: &mut Vec<(usize, Vec<Callee>)>, caller: usize, callee: Callee) {
    match called.iter_mut().find(|(c, _)| *c == caller) {
        Some((_, callees)) if !callees.contains(&callee) => callees.push(callee),
        Some(_) => {}
        None => called.push((caller, vec![callee])),
    }
}

/// Marks local value `s` free in function `i` and the functions it is in, up to the one defining
/// `s` or the value `s` is in, outermost first; whether that added any.
fn mark_free(l: &Lower, functions: &mut [Function], s: SymbolId, i: usize) -> bool {
    let mut owner = l.u.symbol(s).owner;
    while let Some(o) =
        owner.filter(|&o| l.u.symbol(o).kind == Kind::Val && functions.iter().all(|f| f.sym != o))
    {
        owner = l.u.symbol(o).owner;
    }
    let mut chain = Vec::new();
    let mut k = Some(i);
    while let Some(j) = k.filter(|&j| Some(functions[j].sym) != owner) {
        chain.push(j);
        k = functions[j].parent;
    }
    if k.is_none() && functions.iter().any(|f| Some(f.sym) == owner) {
        return false;
    }
    let mut added = false;
    for &j in chain.iter().rev() {
        if functions[j].captured.contains(&s) {
            continue;
        }
        functions[j].captured.push(s);
        added = true;
    }
    added
}
