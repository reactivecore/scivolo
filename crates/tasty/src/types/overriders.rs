// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Members as a subclass of their owner overrides them.

use super::widen::MAX_STEPS;
use super::{Type, TypeId};
use crate::tags::PRIVATE;
use crate::{Kind, SymbolId, Universe};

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

    /// Determines the opaque type by which the class of `prefix`'s type overrides abstract type
    /// member `s`, selected on `prefix`, as `o.T` for `T` of `trait A { type T }` and
    /// `object o extends A { opaque type T = Int }`.
    pub fn overriding_opaque(&mut self, prefix: TypeId, s: SymbolId) -> Option<TypeId> {
        let parts = self.overriders_by_part(prefix, s);
        self.opaque_of_parts(prefix, &parts)
    }

    /// Determines the alias, class or else opaque type by which the class of `prefix`'s type
    /// overrides abstract type member `s` (`overriding_alias`, `overriding_opaque`).
    pub fn overriding_definition(&mut self, prefix: TypeId, s: SymbolId) -> Option<TypeId> {
        let parts = self.overriders_by_part(prefix, s);
        match self.aliases_of_parts(prefix, &parts)[..] {
            [alias] => Some(alias),
            _ => self.opaque_of_parts(prefix, &parts),
        }
    }

    fn opaque_of_parts(&mut self, prefix: TypeId, parts: &[Vec<(SymbolId, SymbolId)>]) -> Option<TypeId> {
        let &(m, _) = parts.iter().flatten().find(|&&(m, _)| self.symbol(m).is_opaque())?;
        Some(self.intern_type(Type::Sym(Some(prefix), m)))
    }

    /// Finds, for each class `overriding_classes` gives, the first alias or class among its
    /// overriders of `s`, seen from `prefix`, without repeating one.
    pub fn part_aliases(&mut self, prefix: TypeId, s: SymbolId) -> Vec<TypeId> {
        let parts = self.overriders_by_part(prefix, s);
        self.aliases_of_parts(prefix, &parts)
    }

    fn aliases_of_parts(&mut self, prefix: TypeId, parts: &[Vec<(SymbolId, SymbolId)>]) -> Vec<TypeId> {
        let mut found = Vec::new();
        for part in parts {
            for &(m, owner) in part {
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
            Type::This(c) => c,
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
