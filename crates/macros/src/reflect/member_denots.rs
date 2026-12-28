// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The members of a class by name as dotty's `findMember` collects and merges them.

use super::Fallible;
use super::type_reprs::DEALIAS_STEPS;
use crate::host::Host;
use names::nme;
use std::collections::HashMap;
use tasty::tags::{OPAQUE, PRIVATE};
use tasty::{Kind, SymbolId, Type, TypeId};

/// The members named alike that `membersNamed` collected, by class.
type Collected = HashMap<SymbolId, Vec<SymbolId>>;

impl Host {
    /// Finds the class whose members a member lookup on `s` sees (dotty's `lookupPrefix`): `s`
    /// for a class, the module class of an object, the class of the widened type of a value, the
    /// class a type alias, abstract type, type parameter or opaque type stands for or is bounded
    /// by, also refined or of a type lambda; none for methods with parameters and other symbols.
    /// Refused for a type or value type that stands for no class, as `type T <: A & B` or
    /// `val v: A & B`.
    pub fn lookup_class(&mut self, s: SymbolId) -> Fallible<Option<SymbolId>> {
        self.known(s)?;
        let info = self.u.info(s);
        self.known_parts(info)?;
        let class = self.class_looked_up(s)?;
        class.map_or(Ok(()), |c| self.known(c))?;
        Ok(class)
    }

    /// Finds the class `lookup_class` completes.
    fn class_looked_up(&mut self, s: SymbolId) -> Fallible<Option<SymbolId>> {
        let kind = self.u.symbol(s).kind;
        if self.u.is_module(s) {
            return Ok(self.u.module_class(s));
        }
        if self.u.is_class(s) {
            return Ok(Some(s));
        }
        let mut info = self.u.info(s);
        if kind.is_term() {
            let widened = self.u.widen(info);
            if let Some(c) = self.u.class_symbol(widened).filter(|&c| self.u.is_class(c)) {
                return Ok(Some(c));
            }
            return match self.u.ty(widened) {
                Type::Method { .. } | Type::Poly { .. } => Ok(None),
                _ => Err("a member of a value whose type stands for no class".into()),
            };
        }
        if !matches!(kind, Kind::Type | Kind::TypeParam) {
            return Ok(None);
        }
        if self.u.symbol(s).flags.has(OPAQUE) {
            info = self.u.opaque_rhs(s).unwrap_or(info);
        }
        self.class_behind(info).map(Some).ok_or("a member of a type that stands for no class".into())
    }

    /// Finds the class behind type `t`, looking through refinements, type lambdas, aliases and
    /// upper bounds: `Default` of `type Aux[R0, A] = Default[A] { type R = R0 }`.
    fn class_behind(&mut self, mut t: TypeId) -> Option<SymbolId> {
        for _ in 0..DEALIAS_STEPS {
            if let Some(c) = self.u.class_symbol(t).filter(|&c| self.u.is_class(c)) {
                return Some(c);
            }
            t = match *self.u.ty(t) {
                Type::Lambda { result: inner, .. }
                | Type::Alias(inner)
                | Type::Bounds(_, inner)
                | Type::Refined(inner, ..)
                | Type::Rec(_, inner)
                | Type::Applied(inner, _) => inner,
                Type::Sym(..) | Type::TypeRef(..) => {
                    let s = self.u.referenced(t)?;
                    let opaque = self.u.symbol(s).flags.has(OPAQUE);
                    if opaque || !self.u.symbol(s).kind.is_type() {
                        return None;
                    }
                    self.u.info(s)
                }
                _ => return None,
            };
        }
        None
    }

    /// Finds the term or type members named `name` of class `c` that `c.this.member(name)`
    /// gives (dotty's `findMember`): those `members_named` collects, each merged into the first
    /// one before it that it matches, keeping the one `preferred` picks (dotty's `meet`).
    /// Refused where dotty keeps two matching members as alternatives: two classes, or a
    /// method with an empty clause and one without in Scala-3-only code.
    pub fn members_by_name(&mut self, c: SymbolId, name: &str, types: bool) -> Fallible<Vec<SymbolId>> {
        self.known_overloads(c, name)?;
        let raw = self.members_named(c, &tasty::decode(name), types, &mut Collected::new());
        self.merged_members(c, raw, types)
    }

    /// Finds the term members named `name` of class `c` that are not private (dotty's
    /// `nonPrivateMember`), as `members_by_name` does: of `class B(g: Int) extends A(g)` the `g` of
    /// `A`, which the parameter of `B` hides.
    pub fn non_private_terms(&mut self, c: SymbolId, name: &str) -> Fallible<Vec<SymbolId>> {
        self.known_overloads(c, name)?;
        let raw = self.non_private_named(c, &tasty::decode(name), false, &mut Collected::new());
        self.merged_members(c, raw, false)
    }

    /// Has the typer complete the terms named `name` of class `c` and its base classes if there are
    /// several, whose types tell which of them match.
    fn known_overloads(&mut self, c: SymbolId, name: &str) -> Fallible<()> {
        let name = tasty::decode(name);
        let mut found = Vec::new();
        for base in self.u.linearization(c) {
            found.extend(self.u.decls_named(base, &name));
        }
        found.retain(|&d| self.u.symbol(d).kind.is_term());
        match found.len() {
            0 | 1 => Ok(()),
            _ => found.into_iter().try_for_each(|d| self.known(d)),
        }
    }

    /// Lists the names of the members of kinds `of` of class `c` in the order they first occur
    /// in its linearization, those private to a base class left out.
    pub fn member_names(&mut self, c: SymbolId, of: fn(Kind) -> bool) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for base in self.u.linearization(c) {
            for d in self.u.symbol(base).decls.clone() {
                let sym = self.u.symbol(d);
                let hidden = base != c && sym.flags.has(PRIVATE);
                if of(sym.kind)
                    && !hidden
                    && !sym.name.starts_with(nme::LOCAL_DUMMY_PREFIX)
                    && !names.contains(&sym.name)
                {
                    names.push(sym.name.clone());
                }
            }
        }
        names
    }

    /// Collects the members named `name` of class `c` (dotty's `membersNamed`): its own
    /// declarations, the last declared first, then the non-private members of its parents, last parent first, each
    /// unless collected before or matched by a declaration of `c`.
    fn members_named(&mut self, c: SymbolId, name: &str, types: bool, seen: &mut Collected) -> Vec<SymbolId> {
        if let Some(found) = seen.get(&c) {
            return found.clone();
        }
        let mut own = self.u.decls_named(c, name);
        own.retain(|&d| self.u.symbol(d).kind.is_type() == types);
        own.reverse();
        let found = match name == nme::CONSTRUCTOR || name == nme::TRAIT_CONSTRUCTOR {
            true => own,
            false => self.add_inherited(c, name, types, own, seen),
        };
        seen.insert(c, found.clone());
        found
    }

    /// Collects the members named `name` of class `c` that are not private, inherited ones that a
    /// private one hides included (dotty's `nonPrivateMembersNamed`).
    fn non_private_named(
        &mut self,
        c: SymbolId,
        name: &str,
        types: bool,
        seen: &mut Collected,
    ) -> Vec<SymbolId> {
        let mut found = self.members_named(c, name, types, seen);
        if !found.iter().any(|&d| self.u.symbol(d).flags.has(PRIVATE)) {
            return found;
        }
        found.retain(|&d| !self.u.symbol(d).flags.has(PRIVATE));
        self.add_inherited(c, name, types, found, seen)
    }

    /// Adds to `own` the inherited members named `name` of class `c` (dotty's `addInherited`).
    fn add_inherited(
        &mut self,
        c: SymbolId,
        name: &str,
        types: bool,
        own: Vec<SymbolId>,
        seen: &mut Collected,
    ) -> Vec<SymbolId> {
        let site = self.u.this_type(c);
        let mut found = own.clone();
        for parent in self.u.parents(c).into_iter().rev() {
            let Some(p) = self.u.class_symbol(parent).filter(|&p| self.u.is_class(p)) else { continue };
            for d in self.non_private_named(p, name, types, seen) {
                if !found.contains(&d) && !own.iter().any(|&o| types || self.same_member(site, o, d)) {
                    found.push(d);
                }
            }
        }
        found
    }
}
