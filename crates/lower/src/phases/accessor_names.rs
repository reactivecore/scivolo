// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/NameKinds.scala
//   compiler/src/dotty/tools/dotc/core/NameOps.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/transform/Mixin.scala
//! The names `Mixin` gives accessors: trait setters `T$_setter_$x_=` (dotty's `TraitSetterName`)
//! and the expanded names `p$T$$x` of private trait members (dotty's `expandedName`).

use crate::Lower;
use crate::symbols::has;
use names::{name_kinds, nme};
use tasty::SymbolId;
use tasty::tags::{FIELDaccessor, LOCAL, PRIVATE};

/// The name of trait `trait_`'s setter of value `x`: `T$_setter_$x_=`, `T` the names of the
/// trait and its owners joined by `$`.
pub fn trait_setter_name(l: &Lower, trait_: SymbolId, x: &str) -> String {
    name_kinds::trait_setter(&trait_prefix(l, trait_), x)
}

/// The name of the getter of setter `x_=` or of trait setter `T$_setter_$x_=`.
pub fn setter_getter_name(setter: &str) -> &str {
    let name = setter.rsplit(name_kinds::TRAIT_SETTER_SEPARATOR).next().unwrap_or(setter);
    name.strip_suffix(name_kinds::SETTER_SUFFIX).unwrap_or(name)
}

/// The name of accessor `s` outside its class: a private trait member's expanded.
pub fn accessor_name(l: &Lower, s: SymbolId) -> String {
    let sym = l.u.symbol(s);
    match sym.owner {
        Some(o) if has(l.u, s, PRIVATE) && l.u.is_trait(o) => {
            name_kinds::expanded(&trait_prefix(l, o), sym.run_name())
        }
        _ => sym.run_name().to_owned(),
    }
}

/// Gives the private accessors of trait `trait_` their expanded names and makes them public.
pub fn expand_private(l: &mut Lower, trait_: SymbolId) {
    for s in l.u.decls(trait_).unwrap_or_default() {
        if has(l.u, s, FIELDaccessor) && has(l.u, s, PRIVATE) {
            let name = name_kinds::expanded(&trait_prefix(l, trait_), &l.u.symbol(s).name);
            l.u.set_lowered_name(s, &name);
            make_public(l, s);
        }
    }
}

/// Makes `s` neither private nor local while lowering.
fn make_public(l: &mut Lower, s: SymbolId) {
    let sym = l.u.symbol(s);
    let (kind, flags) = (sym.kind, sym.flags.without(PRIVATE).without(LOCAL));
    l.u.set_lowered_kind(s, kind, flags);
}

/// `expanded_prefix` of trait `t` as `Mixin` sees it, before `LambdaLift`: for a lifted local
/// trait, its own name without the lifting's prefix and suffix after a `_$` for each term it
/// was in; for a trait of a lifted local class, that class's so and its own name.
fn trait_prefix(l: &Lower, t: SymbolId) -> String {
    let lifted_owner = l.u.symbol(t).owner.filter(|o| l.lifted.local_classes.contains_key(o));
    match (l.lifted.local_classes.get(&t), lifted_owner) {
        (Some(&term), _) => {
            let name = l.u.symbol(t).name.trim_end_matches(|c: char| c.is_ascii_digit());
            let name = name.strip_suffix('$').unwrap_or(name);
            local_prefix(l, name.rsplit('$').next().unwrap_or(name), term)
        }
        (None, Some(o)) => {
            let before = l.lifted.local_names.get(&o).map_or("", String::as_str);
            let owner =
                local_prefix(l, before.strip_suffix('$').unwrap_or(before), l.lifted.local_classes[&o]);
            name_kinds::flat(&owner, &l.u.symbol(t).name)
        }
        (None, None) => l.u.expanded_prefix(t),
    }
}

/// `expanded_prefix` of a lifted local class named `name` before `LambdaLift`, defined in `term`.
fn local_prefix(l: &Lower, name: &str, term: SymbolId) -> String {
    let mut filler = String::new();
    let mut owner = Some(term);
    while let Some(o) = owner.filter(|&o| l.u.symbol(o).kind.is_term()) {
        filler.push_str(name_kinds::TERM_FILLER);
        owner = l.u.symbol(l.lifted.to.get(&o).copied().unwrap_or(o)).owner;
    }
    let enclosing = owner.map(|o| l.u.expanded_prefix(o)).unwrap_or_default();
    name_kinds::flat(&enclosing, &[filler.as_str(), name].concat())
}

/// Gives private member `s` other than a constructor its expanded name `p$C$$x` (`p$O$$$x` in
/// object `O`), `C` the class a lifted or moved static method was defined in, or the current
/// class of the terms it was in, with a `_$` before `x` for each such term, a class
/// constructor's `$init$` spelled `$lessinit$greater`, and makes it neither private nor local
/// (dotty's `ensureNotPrivate`).
pub fn ensure_not_private(l: &mut Lower, s: SymbolId) {
    if !l.u.is_constructor(s) {
        let mut filler = String::new();
        let mut from = l.lifted.from.get(&s).copied();
        while let Some(term) = from.filter(|&t| l.u.symbol(t).kind.is_term()) {
            filler.push_str(name_kinds::TERM_FILLER);
            from = match l.lifted.to.get(&term) {
                Some(&lifted) => l.initial_owner(lifted),
                None => l.u.symbol(term).owner,
            };
        }
        let base = from.or(l.initial_owner(s)).expect("a member's owner");
        let module = if l.u.symbol(base).name.ends_with('$') { "$" } else { "" };
        let own = &l.u.symbol(s).name;
        let own = match own.strip_prefix(&name_kinds::unique_prefix(nme::TRAIT_CONSTRUCTOR)) {
            Some(rest) if !filler.is_empty() && !l.u.is_trait(base) => {
                name_kinds::flat(name_kinds::DEFAULT_GETTER_INIT, rest)
            }
            _ => unique_unqualified(own),
        };
        let prefix = [l.u.expanded_prefix(base).as_str(), module].concat();
        let unexpanded = [filler.as_str(), own.as_str()].concat();
        l.u.set_lowered_name(s, &name_kinds::expanded(&prefix, &unexpanded));
        l.unexpanded.insert(s, unexpanded);
    }
    make_public(l, s);
}

/// `own` as the qualified part of an expanded name: a leading `$N$` loses its last `$`, as a
/// unique name with a prefix ends in its number.
fn unique_unqualified(own: &str) -> String {
    let digits = own.strip_prefix('$').map_or(0, |r| r.bytes().take_while(u8::is_ascii_digit).count());
    match own.get(1 + digits..) {
        Some(rest) if digits > 0 && rest.starts_with('$') => format!("{}{}", &own[..1 + digits], &rest[1..]),
        _ => own.to_owned(),
    }
}
