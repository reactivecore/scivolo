// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The type and field members of classes and types in `quotes.reflect`, and the objects
//! `Symbol.requiredModule` looks up.

use super::{Fallible, Refusal, unsupported};
use crate::host::Host;
use tasty::tags::PRIVATE;
use tasty::{Kind, SymbolId};

impl Host {
    /// `Symbol.typeMembers`: those of class `s`, else those of the type `s` stands for.
    pub fn type_members(&mut self, s: SymbolId) -> Fallible<Vec<SymbolId>> {
        if self.u.is_class(s) || !self.u.symbol(s).kind.is_type() {
            return self.members(s, |k| k.is_type(), None);
        }
        let info = self.u.info(s);
        let found = self.members_of_type(info);
        let mut order = Vec::new();
        self.type_sorted_parents(info, &mut order);
        Ok(self.sorted_members(found, &order))
    }

    /// The fields of `s`, named `name` if it is not empty.
    pub fn field_members(&mut self, s: SymbolId, name: String) -> Fallible<Vec<SymbolId>> {
        let name = (!name.is_empty()).then_some(name.as_str());
        self.members(s, |k| k.is_term() && k != Kind::Def, name)
    }

    pub fn is_alias_type(&mut self, s: SymbolId) -> bool {
        self.u.symbol(s).kind.is_type() && !self.u.is_class(s) && self.u.alias_of(s).is_some()
    }

    /// `Symbol.requiredModule`: the object of path `full`, in a package, its package object or an
    /// object (dotty's `staticRef`).
    pub fn required_module(&mut self, full: String) -> Fallible<SymbolId> {
        let (pkg, name) = full.rsplit_once('.').unwrap_or(("", &full));
        let Some(p) = self.u.package(pkg) else {
            let outer = self.required_module(pkg.to_owned())?;
            let class =
                self.u.module_class(outer).ok_or("Symbol.requiredModule in an object without a class")?;
            let members = self.class_members(class, |k| k.is_term(), Some(name));
            let module = members.into_iter().find(|&d| self.u.is_module(d));
            return module.ok_or(Refusal::gap("Symbol.requiredModule of an object the frontend lacks"));
        };
        let decls = self.u.decls_named(p, name);
        let module = decls.into_iter().find(|&d| self.u.is_module(d)).or_else(|| {
            let objects = self.u.decls_named(p, "package");
            let class =
                objects.into_iter().find(|&d| self.u.is_module(d)).and_then(|m| self.u.module_class(m))?;
            let vals = self.u.decls_named(class, name);
            vals.into_iter().find(|&v| self.u.symbol(v).kind == Kind::Val)
        });
        module.ok_or(Refusal::gap("Symbol.requiredModule of an object the frontend lacks"))
    }

    /// The members of class `s` of kinds `of`, named `name` if given, in the order of dotty's
    /// `Symbol.typeMembers`: by base class in the order of `sortedParents`, the type parameters
    /// of each first in their order, then the others by name; a member is left out when one of
    /// a class earlier in the linearization has its name or it is private to another class.
    /// Refused as `completed` refuses.
    fn members(&mut self, s: SymbolId, of: fn(Kind) -> bool, name: Option<&str>) -> Fallible<Vec<SymbolId>> {
        self.completed(s)?;
        if !self.u.is_class(s) {
            return match self.u.symbol(s).kind.is_type() {
                true => unsupported("the members of a type that is no class"),
                false => Ok(Vec::new()),
            };
        }
        let found = self.class_members(s, of, name);
        let mut order = Vec::new();
        self.sorted_parents(s, &mut order);
        Ok(self.sorted_members(found, &order))
    }

    /// The members of class `s` of kinds `of`, named `name` if given: a member is left out when
    /// one of a class earlier in the linearization has its name or it is private to another class.
    pub fn class_members(&mut self, s: SymbolId, of: fn(Kind) -> bool, name: Option<&str>) -> Vec<SymbolId> {
        let mut found: Vec<SymbolId> = Vec::new();
        for base in self.u.linearization(s) {
            let own: Vec<SymbolId> = (self.u.symbol(base).decls.clone().into_iter())
                .filter(|&d| {
                    let d = self.u.symbol(d);
                    of(d.kind)
                        && !d.name.starts_with(names::nme::LOCAL_DUMMY_PREFIX)
                        && (base == s || !d.flags.has(PRIVATE))
                })
                .filter(|&d| name.is_none_or(|n| self.u.symbol(d).name == n))
                .filter(|&d| !found.iter().any(|&f| self.u.symbol(f).name == self.u.symbol(d).name))
                .collect();
            found.extend(own);
        }
        found
    }

    /// `found` in the order of dotty's `Symbol.typeMembers`: by owner in the order of `order`,
    /// the type parameters of each first in their order, then the others by name.
    fn sorted_members(&mut self, mut found: Vec<SymbolId>, order: &[SymbolId]) -> Vec<SymbolId> {
        found.sort_by_key(|&d| {
            let sym = self.u.symbol(d);
            let placement = sym.owner.and_then(|o| order.iter().position(|&c| c == o)).unwrap_or(usize::MAX);
            let param = sym.kind == Kind::TypeParam;
            let index = sym.owner.and_then(|o| self.u.type_params(o).iter().position(|&p| p == d));
            (placement, !param, index, if param { String::new() } else { sym.name.clone() })
        });
        found
    }

    /// Class `c` and its parents' classes, each followed by theirs, each once (dotty's
    /// `sortedParents`).
    pub fn sorted_parents(&mut self, c: SymbolId, order: &mut Vec<SymbolId>) {
        if order.contains(&c) {
            return;
        }
        order.push(c);
        for p in self.u.parents(c) {
            if let Some(pc) = self.u.class_symbol(p) {
                self.sorted_parents(pc, order);
            }
        }
    }
}
