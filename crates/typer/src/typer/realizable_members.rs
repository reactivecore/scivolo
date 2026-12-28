// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/CheckRealizable.scala
//! The members of the underlying type of a final lazy value in a path: type members with
//! conflicting bounds, conflicting base types, and fields whose types are not realizable.

use super::Typer;
use syntax::config::SourceVersion;
use tasty::tags::{LAZY, MUTABLE, OBJECT, PRIVATE};
use tasty::{ANY, Kind, NOTHING, SymbolId, Type, TypeId};

/// Holds the bounds of the declarations of one type member, seen from the type that has it.
pub struct MemberBounds {
    pub name: String,
    pub bounds: Vec<(TypeId, TypeId)>,
}

impl Typer<'_> {
    /// Determines why `t`, the type of a final lazy value `p` in a path `p.T` or the prefix of a
    /// projection `t#T`, is not realizable:
    /// a type member whose bounds, met across the declarations of `t`'s parts and refinements,
    /// conflict, as `M` of `UpperBound[String] & LowerBound[Int]` with `type M <: U` and
    /// `type M >: T`; under `-source future` also a field of `t` (a `val`, not private, mutable or
    /// lazy) whose type has such a member (dotty's `boundsRealizability` and
    /// `memberRealizability`); also a base type of `t` that intersects two instances of its class
    /// or has a wildcard argument with such bounds. Not reported: the members of higher-kinded type
    /// members.
    pub fn underlying_problem(&mut self, t: TypeId) -> Option<String> {
        let mut checked = Vec::new();
        self.type_problem(t, &mut checked)
    }

    /// Why `t` is not realizable, `checked` holding the fields already looked at.
    fn type_problem(&mut self, t: TypeId, checked: &mut Vec<SymbolId>) -> Option<String> {
        if self.u.is_singleton(t) {
            return None;
        }
        if let Some(why) = self.member_or_base_problem(t) {
            return Some(why);
        }
        if !self.source_version.is_at_least(SourceVersion::FUTURE_VERSION) {
            return None;
        }
        for (cls, field) in self.fields(t) {
            if checked.contains(&field) {
                continue;
            }
            checked.push(field);
            let info = self.u.info(field);
            let info = self.u.as_seen_from(info, t, cls);
            if let Some(why) = self.type_problem(info, checked) {
                let name = self.u.symbol(field).name.clone();
                let shown = self.u.show_user(info);
                return Some(format!(
                    " has a member value {name} which is not a legal path\nsince {name}: {shown}{why}"
                ));
            }
        }
        None
    }

    /// Determines why a type member or a base type of `t` has conflicting bounds (dotty's
    /// `boundsRealizability`).
    pub fn member_or_base_problem(&mut self, t: TypeId) -> Option<String> {
        let members = self.member_bounds(t);
        members.iter().find_map(|m| self.conflicting_bounds(m)).or_else(|| self.base_problem(t))
    }

    /// Gives the message for the bounds of `member` if a lower bound does not conform to an upper one.
    pub fn conflicting_bounds(&mut self, member: &MemberBounds) -> Option<String> {
        let bounds = &member.bounds;
        let consistent =
            bounds.iter().all(|&(lo, _)| bounds.iter().all(|&(_, hi)| self.u.is_subtype(lo, hi)));
        if consistent {
            return None;
        }
        let lo = self.shown_side(bounds.iter().map(|b| b.0).collect(), NOTHING, " | ");
        let hi = self.shown_side(bounds.iter().map(|b| b.1).collect(), ANY, " & ");
        let name = &member.name;
        Some(format!(" has a member {name} with possibly conflicting bounds {lo} <: ... <: {hi}"))
    }

    /// The message for a base type of `t` that is an intersection of two instances of its class,
    /// as `Cell[Int] & Cell[String]` of an invariant `Cell`, or that has a wildcard argument
    /// whose lower bound does not conform to its upper one.
    fn base_problem(&mut self, t: TypeId) -> Option<String> {
        for cls in self.u.base_classes(t) {
            let Some(base) = self.u.base_type(t, cls) else {
                continue;
            };
            match *self.u.ty(base) {
                Type::And(a, b) => {
                    let (a, b) = (self.u.show_user(a), self.u.show_user(b));
                    return Some(format!(" has conflicting base types {a} and {b}"));
                }
                Type::Applied(_, args) => {
                    for arg in self.u.types_of(args).to_vec() {
                        let Some((lo, hi)) = self.u.bounds(arg) else {
                            continue;
                        };
                        if !self.u.is_subtype(lo, hi) {
                            let [base, lo, hi] = [base, lo, hi].map(|s| self.u.show_user(s));
                            return Some(format!(
                                " has a base type {base} with possibly conflicting parameter bounds {lo} <: ... <: {hi}"
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// `sides` joined by `op`, without duplicates and `trivial`.
    fn shown_side(&mut self, mut sides: Vec<TypeId>, trivial: TypeId, op: &str) -> String {
        sides.dedup();
        sides.retain(|&s| s != trivial);
        let shown: Vec<String> = sides.into_iter().map(|s| self.u.show_user(s)).collect();
        if shown.is_empty() {
            return self.u.show_user(trivial);
        }
        shown.join(op)
    }

    /// The type members of `t` with the bounds of their refinements in `t` or its aliases and of their
    /// declarations in `t`'s base classes not overridden in another base class, seen from `t`.
    fn member_bounds(&mut self, t: TypeId) -> Vec<MemberBounds> {
        let mut members: Vec<MemberBounds> = Vec::new();
        let mut add = |name: String, bounds| match members.iter_mut().find(|m| m.name == name) {
            Some(m) => m.bounds.push(bounds),
            None => members.push(MemberBounds { name, bounds: vec![bounds] }),
        };

        let mut parts = vec![t];
        while let Some(p) = parts.pop() {
            let p = self.u.dealias(p);
            match *self.u.ty(p) {
                Type::Refined(parent, name, info) => {
                    if let Some(bounds) = self.type_bounds(info) {
                        add(self.u.name(name).to_owned(), bounds);
                    }
                    parts.push(parent);
                }
                Type::And(l, r) => parts.extend([l, r]),
                _ => {}
            }
        }

        let classes = self.u.base_classes(t);
        for &cls in &classes {
            for d in self.u.decls(cls).unwrap_or_default() {
                if self.u.symbol(d).kind != Kind::Type || self.is_overridden(d, cls, &classes) {
                    continue;
                }
                self.complete(d);
                let info = self.u.info(d);
                let seen = self.u.as_seen_from(info, t, cls);
                if let Some(bounds) = self.type_bounds(seen) {
                    add(self.u.symbol(d).name.clone(), bounds);
                }
            }
        }
        members
    }

    /// Whether type member `d` of class `cls` is overridden by a type member of a class among
    /// `classes` that derives from `cls`.
    fn is_overridden(&mut self, d: SymbolId, cls: SymbolId, classes: &[SymbolId]) -> bool {
        let name = self.u.symbol(d).name.clone();
        classes.iter().any(|&c| {
            c != cls
                && self.u.derives_from(c, cls)
                && self
                    .u
                    .decls(c)
                    .unwrap_or_default()
                    .iter()
                    .any(|&o| self.u.symbol(o).kind == Kind::Type && self.u.symbol(o).name == name)
        })
    }

    /// The fields of `t`'s base classes with their classes: values that are not methods,
    /// objects, private, mutable or lazy (dotty's `fields`, filtered by `memberRealizability`).
    fn fields(&mut self, t: TypeId) -> Vec<(SymbolId, SymbolId)> {
        let mut fields = Vec::new();
        for cls in self.u.base_classes(t) {
            for d in self.u.decls(cls).unwrap_or_default() {
                let sym = self.u.symbol(d);
                let excluded = [PRIVATE, MUTABLE, LAZY, OBJECT].iter().any(|&f| sym.flags.has(f));
                if matches!(sym.kind, Kind::Val | Kind::Param) && !excluded {
                    fields.push((cls, d));
                }
            }
        }
        fields
    }
}
