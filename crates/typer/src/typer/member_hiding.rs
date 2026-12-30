// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! Which member of a base class another member hides in a class's member lookup.

use super::Typer;
use tasty::tags::PRIVATE;
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

impl Typer<'_> {
    /// Whether concrete `m` of a base class replaces abstract `o` found before it in class `c`.
    pub fn concrete_replaces(&mut self, c: SymbolId, o: SymbolId, m: SymbolId) -> bool {
        self.is_concrete(m) && !self.is_concrete(o) && !declared_below(self.u, c, o, m)
    }

    /// Checks whether class `c` has another member in place of `d`, a member of one of its base
    /// classes `classes`, given in linearization order: one found before it, unless that is abstract
    /// and `d` is not, or a concrete one found after it if `d` is abstract.
    pub fn is_hidden_member(&mut self, c: SymbolId, classes: &[SymbolId], d: SymbolId) -> bool {
        let site = crate::defn::type_ref(self.u, c);
        let (owner, name) = (self.u.symbol(d).owner, self.u.symbol(d).name.clone());
        let mut after = false;
        for &base in classes {
            if Some(base) == owner {
                if self.is_concrete(d) {
                    return false;
                }
                after = true;
                continue;
            }
            for m in self.u.decls_named(base, &name) {
                let s = self.u.symbol(m);
                let hides = s.is_term_member()
                    && !s.is_private()
                    && match after {
                        true => self.concrete_replaces(c, d, m),
                        false => !self.concrete_replaces(c, m, d),
                    };
                if hides && self.is_same_completed(site, m, d) {
                    return true;
                }
            }
        }
        false
    }

    /// Whether members `m` and `d` of `site` are the same one (`same_member`) by their types,
    /// completed for it as dotty's `mapInherited` forces them: `implicit def c(x: Int)` hides no
    /// `implicit def c(x: String)` of a trait defined later.
    fn is_same_completed(&mut self, site: TypeId, m: SymbolId, d: SymbolId) -> bool {
        for s in [m, d].into_iter().filter(|&s| self.is_pending(s)).collect::<Vec<_>>() {
            self.complete(s);
        }
        self.completing_types(|t| t.same_member(site, m, d))
    }

    /// Checks whether `this` of class `c` has another member in place of `d`, a member of one of
    /// `classes`, the base classes of `c` and of its given self type: `override def self` of
    /// `Sub` in place of `implicit def self` of `trait A { this: Sub => }` (dotty's
    /// `implicitMembersNamed` of a `ThisType`). A private member of `c` hides none.
    pub fn is_hidden_in_this(&mut self, c: SymbolId, classes: &[SymbolId], d: SymbolId) -> bool {
        let name = self.u.symbol(d).name.clone();
        let named: usize = classes.iter().map(|&b| self.u.decls_named(b, &name).len()).sum();
        if named < 2 {
            return false;
        }

        let class = crate::defn::type_ref(self.u, c);
        let this = self.u.intern_type(Type::This(class));
        let found = self.type_members(this, &name);
        if found.is_empty() || found.contains(&d) {
            return false;
        }
        let private = found.iter().any(|&m| self.u.symbol(m).is_private());
        let self_type = self.u.self_type(c);
        !(private && self.non_private_members(self_type, &name).contains(&d))
    }

    /// Whether one of `o` and `m` is a Java field or a private value and the other a method with
    /// an empty parameter list.
    pub fn signatures_differ(&mut self, o: SymbolId, m: SymbolId) -> bool {
        let value = |t: &mut Self, s: SymbolId| {
            t.u.symbol(s).kind == Kind::Val && (t.u.symbol(s).flags.has(PRIVATE) || t.is_java_member(s))
        };
        value(self, o) && empty_param_list(self.u, m) || value(self, m) && empty_param_list(self.u, o)
    }
}

/// Whether `s` is a method with an empty parameter list, whose signature a value's does not
/// match.
fn empty_param_list(u: &mut Universe, s: SymbolId) -> bool {
    let info = u.info(s);
    u.symbol(s).kind == Kind::Def && u.method(info).is_some_and(|m| m.params.is_empty())
}

/// Whether `o`, a member of class `c` and not private, hides `m` of a base class of its class:
/// `c` declares `o`, or `o` hides `m` in each parent of `c` that inherits `m` (dotty's
/// `mapInherited` dropping what a class's own members match). `Collection.equals` does not hide
/// `Object.equals` in `AbstractCollection`, a child of both, nor in `AbstractQueue` below it.
fn declared_below(u: &mut Universe, c: SymbolId, o: SymbolId, m: SymbolId) -> bool {
    let (Some(a), Some(b)) = (u.symbol(o).owner, u.symbol(m).owner) else { return false };
    if a == b || !u.derives_from(a, b) || u.symbol(o).flags.has(PRIVATE) {
        return false;
    }
    let parents: Vec<SymbolId> = u.parents(c).into_iter().filter_map(|p| u.class_symbol(p)).collect();
    a == c
        || parents
            .into_iter()
            .all(|p| !u.derives_from(p, b) || u.derives_from(p, a) && declared_below(u, p, o, m))
}
