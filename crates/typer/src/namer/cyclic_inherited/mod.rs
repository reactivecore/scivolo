// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! Type members that two parents of a class define through each other (dotty's
//! `checkNonCyclicInherited`).

use crate::typer::Typer;
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use tasty::tags::PRIVATE;
use tasty::{Kind, SymbolId, Type, TypeId};

/// A member name of a class, with whether it names a type.
type MemberName = (String, bool);

/// The members of a class looked up anew while the members it inherits under one name are seen
/// from it, as dotty's `asSeenFrom` reloads the references through `this` of a base class. Its
/// methods take the typer (ADR 0113).
struct InheritedCycles {
    cls: SymbolId,
    /// The names whose members are being seen from `cls`.
    active: Vec<MemberName>,
    /// The names whose members were seen without meeting a cycle.
    done: FxHashSet<MemberName>,
    /// The classes declaring the members of the cycle met.
    cycle_owners: FxHashSet<SymbolId>,
}

impl Typer<'_> {
    /// Checks that seeing the abstract type members of the parents of class `cls` as members of
    /// `cls` does not lead back to them, as in `trait Z extends X with Y` where `X` has
    /// `type A = B; type B` and `Y` has `type A; type B = A`. Each member of `cls` named in the
    /// info of an inherited member through `this` of a base class is seen from `cls` in turn,
    /// except a type's own name in its bounds (a legal F-bound). A cycle through members of two
    /// classes is reported at `span` (dotty's `checkNonCyclicInherited`). Refused: a cycle within
    /// one class, and one of a class with a body.
    pub fn check_non_cyclic_inherited(&mut self, cls: SymbolId, span: Span, has_body: bool) {
        let parents = self.u.parents(cls);
        if parents.len() <= 1 {
            return;
        }
        let names = abstract_type_names(self, &parents);
        let mut c = InheritedCycles {
            cls,
            active: Vec::new(),
            done: FxHashSet::default(),
            cycle_owners: FxHashSet::default(),
        };
        let Some(name) = names.into_iter().find(|n| c.reaches_cycle(self, (n.clone(), true))) else { return };
        match (c.cycle_owners.len() > 1, has_body) {
            (true, false) => self.error_at(span, format!("cyclic reference involving type {name}")),
            (false, _) => self.unsupported_at(span, "cyclic inherited members within one class"),
            (true, true) => self.unsupported_at(span, "cyclic inherited members of a class with a body"),
        }
    }
}

impl InheritedCycles {
    /// Whether seeing the members of `cls`'s parents named `name` from `cls` meets a cycle.
    fn reaches_cycle(&mut self, t: &mut Typer, name: MemberName) -> bool {
        if self.done.contains(&name) {
            return false;
        }
        if let Some(i) = self.active.iter().position(|n| *n == name) {
            let members: Vec<SymbolId> =
                self.active[i..].iter().flat_map(|n| inherited_members(t, self.cls, n)).collect();
            self.cycle_owners = members.into_iter().filter_map(|m| t.u.symbol(m).owner).collect();
            return true;
        }
        self.active.push(name.clone());
        for m in inherited_members(t, self.cls, &name) {
            for next in reloaded_names(t, self.cls, m) {
                if self.reaches_cycle(t, next) {
                    return true;
                }
            }
        }
        self.active.pop();
        self.done.insert(name);
        false
    }
}

/// The names of the abstract type members of `parents` that are not private, each parent's in
/// its linearization's order.
fn abstract_type_names(t: &mut Typer, parents: &[TypeId]) -> Vec<String> {
    let mut names = Vec::new();
    for &p in parents {
        let Some(pc) = t.u.class_symbol(p) else { continue };
        let mut seen = FxHashSet::default();
        for base in t.u.linearization(pc) {
            for m in t.u.symbol(base).decls.clone() {
                let sym = t.u.symbol(m);
                if sym.kind != Kind::Type || sym.flags.has(PRIVATE) || !seen.insert(sym.name.clone()) {
                    continue;
                }
                let name = sym.name.clone();
                let member = t.u.member(pc, name.as_str()).into_iter().find(|&s| t.u.is_type_symbol(s));
                if member.is_some_and(|s| has_bounds(t, s)) {
                    names.push(name);
                }
            }
        }
    }
    names
}

/// Whether `s` is a type member with bounds, not an alias.
fn has_bounds(t: &mut Typer, s: SymbolId) -> bool {
    if t.u.symbol(s).kind != Kind::Type {
        return false;
    }
    t.complete(s);
    let info = t.u.info(s);
    matches!(t.u.ty(info), Type::Bounds(..))
}

/// The members named `name` that the parents of `cls` give it, not private; none of a type `cls`
/// declares itself.
fn inherited_members(t: &mut Typer, cls: SymbolId, (name, is_type): &MemberName) -> Vec<SymbolId> {
    let kind_matches = |u: &tasty::Universe, s: SymbolId| u.is_type_symbol(s) == *is_type;
    if *is_type && t.u.decls_named(cls, name.as_str()).into_iter().any(|s| kind_matches(t.u, s)) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for p in t.u.parents(cls) {
        let Some(pc) = t.u.class_symbol(p) else { continue };
        let members = t.u.member_where(pc, name.as_str(), |u, s| {
            kind_matches(u, s) && !u.symbol(s).flags.has(PRIVATE) && u.symbol(s).kind != Kind::Class
        });
        for m in members {
            if !found.contains(&m) {
                found.push(m);
            }
        }
    }
    found
}

/// The names of the members that the info of `m` selects on `this` of a base class of `cls` other
/// than `cls`; not `m`'s own name, nor a type parameter of the base class (`asSeenFrom` replaces
/// it by the base type's argument).
fn reloaded_names(t: &mut Typer, cls: SymbolId, m: SymbolId) -> Vec<MemberName> {
    t.complete(m);
    let info = t.u.info(m);
    let own = (t.u.symbol(m).name.clone(), t.u.is_type_symbol(m));
    let mut refs = Vec::new();
    t.u.map_type(info, &mut |u, tp| {
        let (pre, name, param) = match *u.ty(tp) {
            Type::Sym(Some(pre), s) => {
                (pre, (u.symbol(s).name.clone(), u.is_type_symbol(s)), u.symbol(s).kind == Kind::TypeParam)
            }
            Type::TypeRef(pre, n) => (pre, (u.name(n).to_owned(), true), false),
            Type::TermRef(pre, n) => (pre, (u.name(n).to_owned(), false), false),
            _ => return None,
        };
        let Type::This(c) = *u.ty(pre) else { return None };
        let base = u.class_symbol(c).filter(|&b| b != cls && u.derives_from(cls, b))?;
        let param = param
            || name.1
                && u.decls_named(base, name.0.as_str()).iter().any(|&s| u.symbol(s).kind == Kind::TypeParam);
        if !param && name != own && !refs.contains(&name) {
            refs.push(name);
        }
        Some(tp)
    });
    refs
}
