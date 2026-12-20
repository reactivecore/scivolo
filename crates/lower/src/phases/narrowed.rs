// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Dependencies.scala
//! The functions lifted into a class enclosing the one they are defined in (dotty's
//! `narrowLogicOwner`): those reading a value captured by an enclosing local class, and those of a
//! local trait using a value from outside it, lifted into the outermost local trait between.

use super::class_calls::captured_value;
use super::dependencies::is_local;
use super::lambda_lift::Function;
use super::local_free::{enclosing_class, is_method, original_owner, top_level, within};
use super::local_lift::TraitMethod;
use super::nested_reads::through_outer;
use super::walk::subtrees;
use crate::{Lower, Result, unsupported};
use rustc_hash::FxHashMap;
use tasty::{Kind, SymbolId};

/// The class function `f` of `class` becomes a method of: the class it is narrowed into, `class`
/// if it needs `this` or on Scala.js, else its top-level class, of the object a function of an
/// `@static` method stays in (`static_lifts::object_home`) before moving (dotty's `logicOwner`).
pub fn home(l: &Lower, class: SymbolId, f: &Function) -> SymbolId {
    let class = super::static_lifts::object_home(l, f.sym).unwrap_or(class);
    match f.into {
        Some(c) => c,
        None if f.this || l.backend == crate::Backend::Js => class,
        None => top_level(l, class),
    }
}

/// Sets the class each of `functions` of `class` is narrowed into, before calls carry it
/// (dotty's `computeLogicOwners`).
pub fn narrow(l: &Lower, class: SymbolId, functions: &mut [Function]) {
    let proxies: FxHashMap<SymbolId, SymbolId> = l
        .lifted
        .trait_methods
        .iter()
        .filter(|&(&m, _)| l.u.symbol(m).owner == Some(class))
        .flat_map(|(_, m)| m.params.iter().map(|p| (p.param, p.value)))
        .collect();
    let traits = enclosing_traits(l, class);
    for f in functions {
        let values =
            subtrees(l.tpd, f.def).into_iter().filter_map(|t| l.tpd.sym(t).and_then(|s| proxies.get(&s)));
        let into = values.map(|&v| outermost(l, &traits, v)).min().map(|i| traits[i]);
        f.into = l.lifted.narrowed.get(&f.sym).copied().or(into);
    }
}

/// The index of the outermost of `traits`, innermost first, that value `v` is defined outside of.
fn outermost(l: &Lower, traits: &[SymbolId], v: SymbolId) -> usize {
    traits.iter().rposition(|&t| !within(l, v, t)).unwrap_or(0)
}

/// Finds the parameter standing for local value `v` of the method of local trait `class`, or its
/// constructor for an initializer, that function `i` of `functions` is in, and narrows that
/// function and those around it into the outermost local trait between `v` and `class` (dotty's
/// `markFree` of a value with a trait as the intermediate class); none outside such a method.
pub fn trait_param(
    l: &Lower,
    functions: &mut [Function],
    i: usize,
    class: SymbolId,
    v: SymbolId,
) -> Option<SymbolId> {
    let owners = std::iter::successors(Some(functions[i].sym), |&s| l.u.symbol(s).owner);
    let member = owners.take_while(|&s| s != class).last()?;
    let value = captured_value(l, v);
    let in_method = l.u.symbol(member).kind == Kind::Def && is_method(l, Some(member));
    let method = match in_method {
        true => l.lifted.trait_methods.get(&member),
        false => constructor_params(l, class),
    };
    let param = method?.params.iter().find(|p| p.value == value)?.param;

    let traits = enclosing_traits(l, class);
    let into = traits[outermost(l, &traits, value)];
    let mut around = Some(i);
    while let Some(j) = around {
        _ = narrow_logic_owner(l, &mut functions[j], into);
        around = functions[j].parent;
    }
    Some(param)
}

/// The parameters standing for local values of the constructor of local trait `class`, if any.
fn constructor_params<'a>(l: &'a Lower, class: SymbolId) -> Option<&'a TraitMethod> {
    let constructor = |m: SymbolId| l.u.is_constructor(m) && l.u.symbol(m).owner == Some(class);
    l.lifted.trait_methods.iter().find(|&(&m, _)| constructor(m)).map(|(_, params)| params)
}

/// Narrows function `f` of `class` reading `C.this` of class `c`: into `c` if a static object
/// enclosing `class` and narrower than where `f` goes, else into `class` (dotty's `narrowTo`).
pub fn narrow_to(l: &Lower, class: SymbolId, f: &mut Function, c: Option<SymbolId>) {
    if c.is_some() && c == f.into {
        return;
    }
    match c.filter(|&c| c != class && l.u.is_static_module(c) && encloses(l, c, class)) {
        Some(c) => _ = narrow_logic_owner(l, f, c),
        None => f.this = true,
    }
}

/// Narrows function `f` into enclosing class `c` if nested deeper than where `f` goes, on Scala.js
/// its own class unless narrowed, which then needs `this` to reach a class instance `c`; whether
/// it did (dotty's `narrowLogicOwner`).
pub fn narrow_logic_owner(l: &Lower, f: &mut Function, c: SymbolId) -> bool {
    if l.backend == crate::Backend::Js && f.into.is_none() {
        let this = !f.this && !l.u.is_static_module(c);
        f.this |= this;
        return this;
    }
    let deeper = !f.this && f.into.is_none_or(|i| i != c && within(l, c, i));
    if deeper {
        f.into = Some(c);
    }
    deeper
}

/// Whether `o` is a non-static, non-local class enclosing `class` before lifting.
pub fn enclosing_instance(l: &Lower, class: SymbolId, o: SymbolId) -> bool {
    l.u.is_class(o)
        && !l.u.is_static_owner(o)
        && !l.lifted.local_classes.contains_key(&o)
        && encloses(l, o, class)
}

/// Whether `class` is in packages and objects only before lifting, not in a method, value or
/// class (dotty's `isStatic` of a class).
pub fn statically_nested(l: &Lower, class: SymbolId) -> bool {
    let owners = std::iter::successors(original_owner(l, class), |&o| original_owner(l, o));
    owners.take_while(|&o| l.u.symbol(o).kind != Kind::Package).all(|o| l.u.is_module_class(o))
}

/// Whether class `o` is `class` or encloses it before lifting.
pub fn encloses(l: &Lower, o: SymbolId, class: SymbolId) -> bool {
    std::iter::successors(Some(class), |&s| original_owner(l, s)).any(|s| s == o)
}

/// `class` and the local traits it is in before lifting, with the traits that are members of
/// those, innermost first.
fn enclosing_traits(l: &Lower, class: SymbolId) -> Vec<SymbolId> {
    let mut out = vec![class];
    while let Some(owner) = original_owner(l, out[out.len() - 1]) {
        let enclosing = enclosing_class(l, owner);
        if !l.u.is_trait(enclosing) || !is_local(l, enclosing) {
            break;
        }
        out.push(enclosing);
    }
    out
}

/// Keeps in `class` the functions narrowed into an enclosing class only through calls that need
/// `this`, and those narrowed for reading the fields of an enclosing local class that need
/// `this` of `class` too, as a lambda in a method of `class` reading `name` captured by
/// `class` and `v` captured by an enclosing local class: their reads of those fields go through
/// the enclosing instances of `class` (dotty's `this.$outer.v$1`), as do their calls of the
/// functions narrowed into it and the lambdas they create (dotty's `this.$outer.h$1()`). Fails
/// where a lambda is narrowed into a local class other than the one of the function it is
/// created in, unless that function stays in `class`.
pub fn check(l: &mut Lower, class: SymbolId, functions: &mut [Function]) -> Result<()> {
    let outside = |f: &Function| f.into.is_some_and(|c| c != class);
    let reading = |l: &Lower, f: &Function| outside(f) && l.lifted.narrowed.contains_key(&f.sym);
    let staying: Vec<usize> =
        (0..functions.len()).filter(|&i| functions[i].this && reading(l, &functions[i])).collect();
    let reads: Vec<_> =
        functions.iter().map(|f| l.lifted.narrowed_reads.remove(&f.sym).unwrap_or_default()).collect();
    for &i in &staying {
        l.lifted.narrowed.remove(&functions[i].sym);
        for &read in &reads[i] {
            through_outer(l, read)?;
        }
    }
    for f in functions.iter_mut().filter(|f| f.this && outside(f)) {
        f.into = None;
    }
    let local =
        |f: &Function| f.into.is_some_and(|c| !l.u.is_static_module(c) && !enclosing_instance(l, class, c));
    for f in functions.iter().filter(|f| f.closure.is_some() && outside(f) && local(f)) {
        let created_apart = f.parent.is_some_and(|p| functions[p].into != f.into);
        if created_apart && !created_in_class(class, functions, f) {
            return unsupported(l.tpd.span(f.def), "lambdas reading values of enclosing local classes");
        }
    }
    Ok(())
}

/// Whether lambda `f` among `functions` of `class` is created in a method of `class`: outside the
/// other functions or in one staying in `class`.
pub fn created_in_class(class: SymbolId, functions: &[Function], f: &Function) -> bool {
    f.parent.is_none_or(|p| functions[p].into.map_or(functions[p].this, |c| c == class))
}
