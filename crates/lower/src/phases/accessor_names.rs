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
    name_kinds::trait_setter(&trait_prefix(l, trait_), derivable_name(x))
}

/// Gives the form of getter name `name` its field's and trait setter's names are made of: without
/// the last `$` of an expanded unique name, as `p$T$$$1` of the getter `p$T$$$1$` of the pair of
/// `private val (a, b) = …` in trait `T`.
pub fn derivable_name(name: &str) -> &str {
    let Some(stripped) = name.strip_suffix('$') else { return name };
    let base = stripped.trim_end_matches(|c: char| c.is_ascii_digit());
    let base = base.strip_suffix(name_kinds::UNIQUE).filter(|_| base.len() < stripped.len());
    match base {
        Some(base) if base.ends_with(name_kinds::EXPAND_SEPARATOR) => stripped,
        _ => name,
    }
}

/// The name of the getter of setter `x_=` or of trait setter `T$_setter_$x_=`.
pub fn setter_getter_name(setter: &str) -> &str {
    let name = setter.rsplit(name_kinds::TRAIT_SETTER_SEPARATOR).next().unwrap_or(setter);
    name.strip_suffix(name_kinds::SETTER_SUFFIX).unwrap_or(name)
}

/// The run-time name of accessor `s` outside its class: a private trait member's expanded.
pub fn accessor_name(l: &Lower, s: SymbolId) -> String {
    outside_name(l, s, l.u.symbol(s).run_name())
}

/// Expands `name`, the name or run-time name of accessor `s`, if `s` is a private trait member.
pub fn outside_name(l: &Lower, s: SymbolId, name: &str) -> String {
    match l.u.symbol(s).owner {
        Some(o) if has(l.u, s, PRIVATE) && l.u.is_trait(o) => name_kinds::expanded(&trait_prefix(l, o), name),
        _ => name.to_owned(),
    }
}

/// Tells whether the getter `s` has another name at run time, as `y` of `@targetName("b") var y`,
/// so that dotty's `Mixin`, which looks for a setter `b_=`, adds a trait setter beside `y_=`.
pub fn is_renamed(l: &Lower, s: SymbolId) -> bool {
    let s = l.u.symbol(s);
    s.run_name() != s.name
}

/// Gives the private accessors of trait `trait_` their expanded names and makes them public.
pub fn expand_private(l: &mut Lower, trait_: SymbolId) {
    for s in l.u.decls(trait_).unwrap_or_default() {
        if has(l.u, s, FIELDaccessor) && has(l.u, s, PRIVATE) {
            let name = outside_name(l, s, &l.u.symbol(s).name);
            let target = l.u.symbol(s).target.as_deref().map(|t| outside_name(l, s, t));
            l.u.set_lowered_name(s, &name);
            if let Some(target) = target {
                l.u.set_lowered_target(s, &target);
            }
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

/// `expanded_prefix` of class `c` as `Mixin` sees it, before `LambdaLift` (dotty's
/// `fullNameSeparated`): for a lifted local class or a class in one, its enclosing class's, a
/// `_$` for each term it was in, then its name before lifting, an object's without its `$`.
fn trait_prefix(l: &Lower, c: SymbolId) -> String {
    let term = l.lifted.local_classes.get(&c).copied();
    let Some(mut owner) = term.or(l.u.symbol(c).owner).filter(|_| term.is_some() || in_lifted(l, c)) else {
        return l.u.expanded_prefix(c);
    };
    let mut filler = String::new();
    while l.u.symbol(owner).kind.is_term() {
        filler.push_str(name_kinds::TERM_FILLER);
        let Some(o) = l.u.symbol(owner).owner else { break };
        owner = o;
    }
    let enclosing = trait_prefix(l, owner);
    let name = match l.lifted.local_names.get(&c) {
        Some(before) => before.as_str(),
        None if term.is_some() => {
            let name = l.u.symbol(c).name.trim_end_matches(|c: char| c.is_ascii_digit());
            let name = name.strip_suffix('$').unwrap_or(name);
            name.rsplit('$').next().unwrap_or(name)
        }
        None => &l.u.symbol(c).name,
    };
    let name = tasty::module_name(name).unwrap_or(name);
    name_kinds::flat(&enclosing, &[filler.as_str(), name].concat())
}

/// Whether symbol `s` is in a lifted local class.
fn in_lifted(l: &Lower, s: SymbolId) -> bool {
    std::iter::successors(l.u.symbol(s).owner, |&o| l.u.symbol(o).owner)
        .any(|o| l.lifted.local_classes.contains_key(&o))
}

/// Gives private member `s` other than a constructor its expanded name `p$C$$x` (`p$O$$$x` in
/// object `O`), `C` the class a lifted or moved static method was defined in, or the current
/// class of the terms it was in, with a `_$` before `x` for each such term, a class
/// constructor's `$init$` spelled `$lessinit$greater`, and makes it neither private nor local
/// (dotty's `ensureNotPrivate`). The name given by `@targetName` is expanded alike.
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
        let prefix = [l.u.expanded_prefix(base).as_str(), module].concat();
        let in_trait = l.u.is_trait(base);
        let unexpanded = unexpanded_name(&l.u.symbol(s).name, &filler, in_trait);
        let target = l.u.symbol(s).target.as_deref().map(|t| unexpanded_name(t, &filler, in_trait));

        l.u.set_lowered_name(s, &name_kinds::expanded(&prefix, &unexpanded));
        if let Some(target) = target {
            l.u.set_lowered_target(s, &name_kinds::expanded(&prefix, &target));
        }
        l.unexpanded.insert(s, unexpanded);
    }
    make_public(l, s);
}

/// Gives the part after the class of the expanded name of a private member named `own`, of a trait
/// if `in_trait`, `filler` the `_$` of each term it was lifted out of.
fn unexpanded_name(own: &str, filler: &str, in_trait: bool) -> String {
    if filler.is_empty() {
        return own.to_owned();
    }
    let own = match own.strip_prefix(&name_kinds::unique_prefix(nme::TRAIT_CONSTRUCTOR)) {
        Some(rest) if !in_trait => name_kinds::flat(name_kinds::DEFAULT_GETTER_INIT, rest),
        _ => unique_after_filler(own),
    };
    [filler, own.as_str()].concat()
}

/// Gives `own` as it follows the `_$` of an expanded name: a leading `$N$`, the unique name of the
/// empty name, loses its last `$`, as the unique name of `_$` is `_$$N`.
fn unique_after_filler(own: &str) -> String {
    let digits = own.strip_prefix('$').map_or(0, |r| r.bytes().take_while(u8::is_ascii_digit).count());
    match own.get(1 + digits..) {
        Some(rest) if digits > 0 && rest.starts_with('$') => format!("{}{}", &own[..1 + digits], &rest[1..]),
        _ => own.to_owned(),
    }
}
