// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The members of packages by name in `quotes.reflect`: `fieldMember`, `typeMember`,
//! `methodMember` and the named declarations of a package value or class.

use super::package_values::Seen;
use super::{Fallible, Refusal};
use crate::host::Host;
use names::nme;
use tasty::tags::PRIVATE;
use tasty::{Kind, SymbolId};

/// The refusal of a listing of the declarations or members of a package, whose order dotty takes
/// from the class path and its name tables.
pub const LISTED: Refusal = Refusal::gap("the declarations or members of a package");

/// The refusal of a package whose files or package objects fail to load.
const UNLOADED: Refusal = Refusal::gap("the members of a package whose files fail to load");

/// The refusal of a member name of a package that several definitions of the kind asked have.
const SEVERAL: Refusal = Refusal::gap("a member name of a package that several definitions have");

impl Host {
    /// `Symbol.fieldMember(name)` of package `p`: the object, value or package of its members
    /// named `name`, a package as its value; refused where several are.
    pub fn package_field_member(&mut self, p: SymbolId, name: &str) -> Fallible<Option<Seen>> {
        let mut found = self.package_members(p, name, false)?;
        found.retain(|&m| self.u.symbol(m).kind != Kind::Def);
        let found = one(found)?;
        Ok(found.map(|s| Seen { sym: s, package_value: self.u.symbol(s).kind == Kind::Package }))
    }

    /// `Symbol.typeMember(name)` of package `p`: the class, object class of the class path, type
    /// alias or package class of its members named `name`; refused where several are.
    pub fn package_type_member(&mut self, p: SymbolId, name: &str) -> Fallible<Option<SymbolId>> {
        let mut found = self.package_members(p, name, true)?;
        found.retain(|&m| !self.u.is_module_class(m) || self.definition(m).is_none());
        one(found)
    }

    /// `Symbol.methodMember(name)` of package `p`: the top-level method named `name`; refused
    /// for overloads, for a class a package object exports, and for `methodMembers`.
    pub fn package_method_member(&mut self, p: SymbolId, name: &str) -> Fallible<Vec<SymbolId>> {
        if name.is_empty() {
            return Err(LISTED);
        }
        let mut found = self.package_members(p, name, false)?;
        found.retain(|&m| self.u.symbol(m).kind == Kind::Def && !self.u.is_constructor(m));
        if let Some(pkg) = self.declaring_package(p) {
            let types = self.package_object_members(pkg, name, true).ok_or(UNLOADED)?;
            self.exported_class_proxy(&types)?;
        }
        Ok(one(found)?.into_iter().collect())
    }

    /// The declarations of package `p` of kind `what` named `name` (dotty's `typeRef.decls`):
    /// its classes, objects, object classes, packages and package objects, never a method or a
    /// top-level type alias; `memberType` leaves object classes out, whose names differ from
    /// the one asked in dotty. A package is a value among fields, a class among types. Lists
    /// them as `package_listing` for an empty `name`; `declaredMethods` is empty.
    pub fn package_declared(&mut self, p: SymbolId, what: &str, name: &str) -> Fallible<Vec<Seen>> {
        if what == "methods" {
            return Ok(Vec::new());
        }
        if name.is_empty() {
            return self.package_listing(p, what);
        }
        if !matches!(what, "fields" | "types" | "memberType") {
            return Err(LISTED);
        }
        let is_type = what != "fields";
        let mut found = self.own_members(p, name, is_type)?;
        found.retain(|&d| match what {
            "memberType" => !self.u.is_module_class(d),
            _ => self.u.symbol(d).kind != Kind::Def,
        });
        let seen = |d: SymbolId, package: bool| Seen { sym: d, package_value: package && !is_type };
        Ok(found.into_iter().map(|d| seen(d, self.u.symbol(d).kind == Kind::Package)).collect())
    }

    /// Finds the members of package `p` named `name`, the types if `is_type`, packages among both
    /// (dotty's `PackageClassDenotation.computeMembersNamed`): those of its package objects with
    /// the constructor proxies of their classes, then its own declarations; of `scala` only its
    /// own if it has some; of the root only its own.
    pub fn package_members(&mut self, p: SymbolId, name: &str, is_type: bool) -> Fallible<Vec<SymbolId>> {
        let own = self.own_members(p, name, is_type)?;
        let Some(pkg) = self.declaring_package(p) else { return Ok(own) };
        if self.at_root(p) || pkg == self.u.defn().scala && !own.is_empty() {
            return Ok(own);
        }
        let mut found = self.package_object_members(pkg, name, is_type).ok_or(UNLOADED)?;
        if !is_type {
            let types = self.package_object_members(pkg, name, true).ok_or(UNLOADED)?;
            found.extend(self.package_object_proxies(&types));
        }
        for m in own {
            if !found.contains(&m) {
                found.push(m);
            }
        }
        Ok(found)
    }

    /// The declarations of package `p` named `name`, the types if `is_type`, packages among both:
    /// of the root and `_root_` only packages, of the empty package the root's others; none of a
    /// package `Symbol.required*` made; a `java.*` class the JDK of the release lacks left out.
    fn own_members(&mut self, p: SymbolId, name: &str, is_type: bool) -> Fallible<Vec<SymbolId>> {
        let Some(pkg) = self.declaring_package(p) else { return Ok(Vec::new()) };
        let at_root = self.at_root(p);
        if at_root && name == nme::EMPTY_PACKAGE {
            return Ok(vec![self.empty_package()]);
        }
        let mut all = self.u.decl(pkg, name).map_err(|_| UNLOADED)?;
        all.retain(|&d| self.u.symbol(d).owner == Some(pkg) && !self.jdk_lacks(d));
        let found: Vec<SymbolId> = (all.iter().copied())
            .filter(|&d| {
                let s = self.u.symbol(d);
                let package = s.kind == Kind::Package;
                let part = if at_root { package } else { pkg == p || !package };
                part && (package || s.kind.is_type() == is_type)
            })
            .collect();
        match found.is_empty() && !at_root {
            true => self.loader_companion(pkg, &all, name, is_type),
            false => Ok(found),
        }
    }

    /// The package whose declarations package `p` has: the root for `_root_` and the empty
    /// package, whose definitions are the root's here; none for a package `Symbol.required*` made.
    pub fn declaring_package(&mut self, p: SymbolId) -> Option<SymbolId> {
        let root = self.u.root();
        match () {
            _ if self.made.phantoms.values().any(|&q| q == p) => None,
            _ if self.is_root_package(p) || Some(p) == self.made.empty_package => Some(root),
            _ => Some(p),
        }
    }

    /// Determines whether `p` is the root package's class or value.
    fn at_root(&self, p: SymbolId) -> bool {
        p == self.u.root() || self.is_root_package(p)
    }

    /// Finds the non-private members named `name` of the package objects of package `pkg`, the
    /// types but object classes if `is_type`, inherited ones too but not those of `Any`,
    /// `Matchable`, `Object` and `AnyVal` (dotty's `PackageClassDenotation.computeMembersNamed`);
    /// none where the package objects fail to load.
    pub fn package_object_members(
        &mut self,
        pkg: SymbolId,
        name: &str,
        is_type: bool,
    ) -> Option<Vec<SymbolId>> {
        let defn = self.u.defn();
        let top = [Some(defn.any), Some(defn.matchable), Some(defn.object), defn.any_val];
        let mut found = Vec::new();
        for o in self.u.package_objects(pkg).ok()? {
            found.extend(self.u.member_where(o, name, |u, m| {
                let s = u.symbol(m);
                let kind = s.kind.is_type() == is_type && !u.is_module_class(m);
                kind && !s.flags.has(PRIVATE) && !top.contains(&s.owner)
            }));
        }
        Some(found)
    }
}

/// The one symbol of `found`, if any; refused where there are several.
fn one(found: Vec<SymbolId>) -> Fallible<Option<SymbolId>> {
    match found[..] {
        [] => Ok(None),
        [s] => Ok(Some(s)),
        _ => Err(SEVERAL),
    }
}
