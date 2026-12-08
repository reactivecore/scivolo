// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Members as a subclass of their owner overrides them.

use super::widen::MAX_STEPS;
use super::{Type, TypeId};
use crate::tags::PRIVATE;
use crate::{ANY, Kind, NOTHING, SymbolId, Universe};

impl Universe {
    /// The alias or class by which the class of term `prefix`'s type as seen from its own prefix,
    /// or of `prefix` a `this`, overrides abstract type member `s`, seen from `prefix`: the first
    /// of `overriders` that is one; `None` where the parts of an intersection `B & C` override
    /// `s` by different ones.
    pub fn overriding_alias(&mut self, prefix: TypeId, s: SymbolId) -> Option<TypeId> {
        match self.part_aliases(prefix, s)[..] {
            [alias] => Some(alias),
            _ => None,
        }
    }

    /// Finds, for each class `overriding_classes` gives, the first alias or class among its
    /// overriders of `s`, seen from `prefix`, without repeating one.
    fn part_aliases(&mut self, prefix: TypeId, s: SymbolId) -> Vec<TypeId> {
        let mut found = Vec::new();
        for part in self.overriders_by_part(prefix, s) {
            for (m, owner) in part {
                let alias = match self.symbol(m).kind {
                    Kind::Class => Some(self.intern_type(Type::Sym(Some(prefix), m))),
                    _ => self.alias_of(m).map(|alias| self.as_seen_from(alias, prefix, owner)),
                };
                if let Some(alias) = alias {
                    if !found.contains(&alias) {
                        found.push(alias);
                    }
                    break;
                }
            }
        }
        found
    }

    /// Determines the value or abstract type a reference to `s` means on its new prefix `q`
    /// (dotty's `NamedType.withPrefix`): the member of that name of `q`, as the `val a` of an
    /// object overriding `a` of its parent, or `type Seq = String` of `class Join` on `Join.this`
    /// overriding `type Seq` of its parent, also by an opaque type; a private one, an opaque
    /// type, a type on another prefix than a `this`, or one without such a member stays `s`.
    pub fn member_on_prefix(&mut self, q: TypeId, s: SymbolId) -> SymbolId {
        let kind = self.symbol(s).kind;
        let abstract_type = kind == Kind::Type
            && matches!(self.ty(q), Type::This(_))
            && !self.symbol(s).is_opaque()
            && self.alias_of(s).is_none();
        if !(kind == Kind::Val || abstract_type) || self.symbol(s).flags.has(PRIVATE) {
            return s;
        }
        let name = self.interned_name(s);
        let found = self.resolve(q, name, kind == Kind::Type);
        found.filter(|&m| self.symbol(m).kind == kind).unwrap_or(s)
    }

    /// Intersects the bounds of abstract type member `s` and of the abstract types overriding
    /// it in the class of `prefix`, seen from `prefix` (dotty's `Denotation.meet` of the
    /// members named alike): `Lambda` as the upper bound of `binder`'s type `BT` in
    /// `class ParamRef extends BoundType { type BT <: Lambda }`, `CharSequence & Comparable[String]`
    /// for `T` in `abstract class E extends B with C` of a `B` with `type T <: CharSequence` and
    /// a `C` with `type T <: Comparable[String]`; `Int | String .. Int & String` for `T` of
    /// `B & C` with `type T = Int` in `B` and `type T = String` in `C`. `None` without an
    /// overrider, or if one is an alias or a class and `overriding_alias` gives it.
    pub fn overriding_bounds(&mut self, prefix: TypeId, s: SymbolId) -> Option<TypeId> {
        let overriders = self.overriders(prefix, s);
        let aliases = self.part_aliases(prefix, s);
        if overriders.is_empty() || aliases.len() == 1 {
            return None;
        }
        let mut met = self.symbol(s).owner.and_then(|base| self.bounds_seen_from(s, base, prefix));
        let abstract_bounds = overriders.into_iter().map(|(m, owner)| match self.symbol(m).kind {
            Kind::Type => self.bounds_seen_from(m, owner, prefix),
            _ => None,
        });
        let abstract_bounds: Vec<Option<(TypeId, TypeId)>> = abstract_bounds.collect();
        let points = aliases.iter().map(|&a| Some((a, a)));
        let conflicting = !aliases.is_empty();
        for bounds in abstract_bounds.into_iter().chain(points) {
            let Some((lo, hi)) = bounds else {
                match conflicting {
                    true => continue,
                    false => return None,
                }
            };
            met = Some(match met {
                Some((lo2, hi2)) => {
                    (self.met_side(lo2, lo, NOTHING, false), self.met_side(hi2, hi, ANY, true))
                }
                None => (lo, hi),
            });
        }
        let (lo, hi) = met?;
        Some(self.intern_type(Type::Bounds(lo, hi)))
    }

    /// Joins bounds `a` and `b`: `a & b` if `and`, over the parameters of type lambdas, else
    /// `a | b`; one of them if they are equal or the other is `trivial`.
    fn met_side(&mut self, a: TypeId, b: TypeId, trivial: TypeId, and: bool) -> TypeId {
        match () {
            _ if a == b || b == trivial => a,
            _ if a == trivial => b,
            _ if and => self.and_type(a, b),
            _ => self.intern_type(Type::Or(a, b, false)),
        }
    }

    /// The bounds of abstract type member `m` of class `owner`, seen from `prefix`; of a
    /// higher-kinded one bounded as `[X] =>> >: L <: H`, the type lambdas `[X] =>> L` and
    /// `[X] =>> H`.
    fn bounds_seen_from(&mut self, m: SymbolId, owner: SymbolId, prefix: TypeId) -> Option<(TypeId, TypeId)> {
        let info = self.info(m);
        let higher_kinded =
            |u: &Self, t| matches!(*u.ty(t), Type::Lambda { result, .. } if u.bounds(result).is_some());
        if !matches!(self.ty(info), Type::Bounds(..)) && !higher_kinded(self, info) {
            return None;
        }
        let seen = self.as_seen_from(info, prefix, owner);
        match *self.ty(seen) {
            Type::Bounds(lo, hi) => Some((lo, hi)),
            Type::Lambda { binder, params, result } => {
                let (lo, hi) = self.bounds(result)?;
                let lo = self.intern_type(Type::Lambda { binder, params, result: lo });
                Some((lo, self.intern_type(Type::Lambda { binder, params, result: hi })))
            }
            _ => None,
        }
    }

    /// Finds the type members and classes named as abstract type member `s` that the class of
    /// `prefix`'s type and its base classes declare, other than `s` and those of `s`'s owner's
    /// base classes, with their owners, in linearization order; for an intersection
    /// `B[Int] & C`, those of `B` and then those of `C` (dotty's `AndType` member lookup).
    pub fn overriders(&mut self, prefix: TypeId, s: SymbolId) -> Vec<(SymbolId, SymbolId)> {
        let mut found: Vec<(SymbolId, SymbolId)> = Vec::new();
        for (m, c) in self.overriders_by_part(prefix, s).into_iter().flatten() {
            if found.iter().all(|&(f, _)| f != m) {
                found.push((m, c));
            }
        }
        found
    }

    /// Finds `overriders` of `s` in each class `overriding_classes` gives, one list per class.
    fn overriders_by_part(&mut self, prefix: TypeId, s: SymbolId) -> Vec<Vec<(SymbolId, SymbolId)>> {
        let Some(base) = self.symbol(s).owner else { return Vec::new() };
        let name = self.interned_name(s);
        let mut parts = Vec::new();
        for cls in self.overriding_classes(prefix, s) {
            let mut found = Vec::new();
            for c in self.linearization(cls) {
                if self.derives_from(base, c) {
                    continue;
                }
                for m in self.decl(c, name).unwrap_or_default() {
                    let private = c != cls && self.symbol(m).flags.has(PRIVATE);
                    if !private && matches!(self.symbol(m).kind, Kind::Type | Kind::Class) {
                        found.push((m, c));
                    }
                }
            }
            parts.push(found);
        }
        parts
    }

    /// The classes of term `prefix`'s type, of `prefix` a `this`, or of type `prefix` (the prefix
    /// of a projection `C#T` or of a member of an unstable receiver), through aliases, singleton
    /// types (`l.tail` with `tail: E`, `type E = Empty.type`), upper bounds and the parts of
    /// intersections, that are proper subclasses of type member `s`'s owner; of an intersection,
    /// also its parts' other classes, whose members named as `s` dotty meets with `s` (`Box & Other`
    /// with `type A` in `Box` and `type A <: String` in `Other`).
    fn overriding_classes(&mut self, prefix: TypeId, s: SymbolId) -> Vec<SymbolId> {
        let (Kind::Type, Some(base)) = (self.symbol(s).kind, self.symbol(s).owner) else { return Vec::new() };
        let declared = match *self.ty(prefix) {
            Type::Sym(p, term) if self.symbol(term).kind.is_term() => self.term_type(p, term),
            Type::TermRef(p, _) => {
                let Some(term) = self.resolve_ref(prefix) else { return Vec::new() };
                self.term_type(Some(p), term)
            }
            Type::This(c) => match self.class_symbol(c) {
                Some(k) if self.given_self_type(k).is_some() => self.self_type(k),
                _ => c,
            },
            _ => prefix,
        };

        let (mut parts, mut classes) = (vec![(declared, false)], Vec::new());
        for _ in 0..MAX_STEPS {
            let Some((part, in_and)) = parts.pop() else { break };
            let mut part = self.widened_dealiased(part);
            while let Type::Refined(parent, ..) | Type::Rec(_, parent) = *self.ty(part) {
                part = self.widened_dealiased(parent);
            }
            if let Type::And(l, r) = *self.ty(part) {
                parts.extend([(r, true), (l, true)]);
                continue;
            }
            let Some(cls) = self.class_symbol(part) else {
                parts.extend(self.abstract_upper(part).map(|hi| (hi, in_and)));
                continue;
            };
            if cls != base && (in_and || self.derives_from(cls, base)) && !classes.contains(&cls) {
                classes.push(cls);
            }
        }
        classes
    }

    /// Widens and dealiases `t` until neither changes it, at most `MAX_STEPS` times.
    fn widened_dealiased(&mut self, mut t: TypeId) -> TypeId {
        for _ in 0..MAX_STEPS {
            let widened = self.widen(t);
            let next = self.dealias(widened);
            if next == t {
                break;
            }
            t = next;
        }
        t
    }
}
