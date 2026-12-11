// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The members of a class by name as dotty's `findMember` collects and merges them.

use super::Fallible;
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
    /// by; none for methods with parameters and other symbols. Refused for a type or value type
    /// that stands for no class, as `type T <: A { def g: Int }` or `val v: A & B`.
    pub fn lookup_class(&mut self, s: SymbolId) -> Fallible<Option<SymbolId>> {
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
        let class = self.u.class_symbol(info).filter(|&c| self.u.is_class(c));
        class.map(Some).ok_or("a member of a type that stands for no class".into())
    }

    /// Finds the term or type members named `name` of class `c` that `c.this.member(name)`
    /// gives (dotty's `findMember`): those `members_named` collects, each merged into the first
    /// one before it that it matches, keeping the one `preferred` picks (dotty's `meet`).
    /// Refused where dotty keeps two matching members as alternatives: two classes, or a
    /// method with an empty clause and one without in Scala-3-only code.
    pub fn members_by_name(&mut self, c: SymbolId, name: &str, types: bool) -> Fallible<Vec<SymbolId>> {
        let name = tasty::decode(name);
        let raw = self.members_named(c, &name, types, &mut Collected::new());
        let site = self.u.this_type(c);
        let mut merged: Vec<SymbolId> = Vec::new();
        for d in raw {
            let first = merged.iter().position(|&m| m == d || types || self.same_member(site, m, d));
            match first {
                Some(i) => merged[i] = self.preferred(c, merged[i], d)?,
                None => merged.push(d),
            }
        }
        Ok(merged)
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
            let mut inherited = self.members_named(p, name, types, seen);
            if inherited.iter().any(|&d| self.u.symbol(d).flags.has(PRIVATE)) {
                inherited.retain(|&d| !self.u.symbol(d).flags.has(PRIVATE));
                inherited = self.add_inherited(p, name, types, inherited, seen);
            }
            for d in inherited {
                if !found.contains(&d) && !own.iter().any(|&o| types || self.same_member(site, o, d)) {
                    found.push(d);
                }
            }
        }
        found
    }

    /// Picks of matching members `a` and `b` of class `c` the one dotty's `mergeSingleDenot`
    /// keeps: the one `sym_score` scores higher, `a` on a tie.
    fn preferred(&mut self, c: SymbolId, a: SymbolId, b: SymbolId) -> Fallible<SymbolId> {
        if a == b {
            return Ok(a);
        }
        if self.u.is_class(a) && self.u.is_class(b) {
            return Err("a member type that two unrelated classes declare".into());
        }
        let pre = self.u.linearization(c);
        let (kept, other) = if self.sym_score(a, b, &pre) >= 0 { (a, b) } else { (b, a) };
        if self.empty_clause(kept) != self.empty_clause(other) && !self.loosely_nullary(kept, other)? {
            return Err("matching members, one with an empty parameter clause and one without".into());
        }
        Ok(kept)
    }

    /// Whether `a` or `b` matches a method with an empty clause and one without alike (dotty's
    /// `matchNullaryLoosely`): it or a member it overrides is Java-defined, of `Any` or of a
    /// Scala 2 class.
    fn loosely_nullary(&mut self, a: SymbolId, b: SymbolId) -> Fallible<bool> {
        for m in [a, b] {
            let mut related = self.all_overridden_symbols(m)?;
            related.push(m);
            let any = self.u.defn().any;
            let loose = related.into_iter().any(|r| {
                let owner = self.u.symbol(r).owner;
                self.u.is_java_defined(r) || owner == Some(any) || owner.is_some_and(|o| self.u.is_scala2(o))
            });
            if loose {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether method `m` has exactly one parameter clause, an empty one.
    fn empty_clause(&mut self, m: SymbolId) -> bool {
        if self.u.symbol(m).kind != Kind::Def {
            return false;
        }
        let info = self.u.info(m);
        let clauses = self.u.param_clauses(info);
        self.u.poly(info).is_none() && clauses.len() == 1 && clauses[0].1.is_empty()
    }

    /// Whether term members `a` and `b` of `site` are the same member, one overriding the other.
    pub fn same_member(&mut self, site: TypeId, a: SymbolId, b: SymbolId) -> bool {
        match (self.u.symbol(a).kind == Kind::Def, self.u.symbol(b).kind == Kind::Def) {
            (true, true) => self.u.matches(site, a, b) || self.is_nullary(a) && self.is_nullary(b),
            (true, false) => self.is_nullary(a),
            (false, true) => self.is_nullary(b),
            (false, false) => true,
        }
    }

    /// Whether method `m` takes no type parameters and no or one empty non-implicit clause.
    fn is_nullary(&mut self, m: SymbolId) -> bool {
        let info = self.u.info(m);
        let clauses = self.u.param_clauses(info);
        self.u.poly(info).is_none()
            && (clauses.is_empty() || clauses.len() == 1 && !clauses[0].0 && clauses[0].1.is_empty())
    }
}
