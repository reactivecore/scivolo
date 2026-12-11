// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//   compiler/src/dotty/tools/dotc/core/Symbols.scala

use super::symbols::local;
use super::{Fallible, Refusal};
use crate::host::Host;
use names::nme;
use tasty::tags::PRIVATE;
use tasty::{Flags, Kind, SymbolId};

/// What a `Symbol.required*` lookup asks for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Required {
    Package,
    Class,
    Module,
    Method,
}

/// The refusal of a path naming no member where dotty answers a stub symbol.
const STUB: Refusal = Refusal::gap("Symbol.required* of a missing definition, a stub symbol in dotty");

/// The refusal of a `requiredPackage` path naming no package, a new package in dotty.
const MISSING_PACKAGE: Refusal = Refusal::gap("Symbol.requiredPackage of a missing package");

/// The refusal of a package whose package objects fail to load.
const UNLOADED: Refusal = Refusal::gap("Symbol.required* in a package whose package objects fail to load");

/// The refusal of an overloaded name of which not exactly one symbol is of the kind asked.
const AMBIGUOUS: Refusal = Refusal::gap("Symbol.required* of an overloaded name");

impl Host {
    /// Looks up the symbol of static path `path` for `Symbol.requiredPackage`, `requiredClass`,
    /// `requiredModule` or `requiredMethod` (dotty's `staticRef` and `requiredSymbol`):
    /// - a class of one name is looked up in the empty package, every other path starts in the
    ///   root package, which holds only packages: `requiredModule("Holder.Inner")` does not find
    ///   an object `Holder` of the empty package;
    /// - each next name is a member of the term the path names so far: of a package also of its
    ///   package objects' non-private ones, inherited too, for `requiredPackage` only the
    ///   package's own declaration;
    /// - for `requiredModule` and `requiredClass`, a term name a package lacks names a new empty
    ///   package (dotty's `missingHook`), the same one for the rest of the expansion: the path
    ///   above gives the package `Holder.Inner`, `requiredMethod("p.nope")` the package `p.nope`;
    /// - of several symbols of a name, the one of the kind asked, a method for `requiredMethod`; a
    ///   single one is taken as it is, for `requiredMethod` also a `val`, for `requiredClass`
    ///   `Any` where it is no class.
    ///
    /// Refuses a name a class or object lacks, where dotty answers a stub symbol, a package
    /// `requiredPackage` does not find, where dotty makes one, and an
    /// overloaded name of which not exactly one symbol is of the kind asked, an error in dotty.
    pub fn required(&mut self, path: &str, asked: Required) -> Fallible<SymbolId> {
        if asked == Required::Class && path == "scala.<repeated>" {
            typer::unpickle::define_specials(&mut self.u)?;
        }
        let is_package = asked == Required::Package;
        let (prefix, last) = path.rsplit_once('.').map_or((None, path), |(p, l)| (Some(p), l));
        let mut owner = self.u.root();
        for name in prefix.into_iter().flat_map(|p| p.split('.')) {
            let found = self.static_member(owner, name, false, is_package)?;
            owner = found.iter().copied().find(|&s| self.u.symbol(s).kind != Kind::Def).unwrap_or(found[0]);
        }
        let found = self.static_member(owner, last, asked == Required::Class, is_package)?;
        let chosen = match found[..] {
            [one] => one,
            _ => {
                let mut fitting = found.into_iter().filter(|&s| self.is_required(s, asked));
                match (fitting.next(), fitting.next()) {
                    (Some(s), None) => s,
                    _ => return Err(AMBIGUOUS),
                }
            }
        };
        match asked == Required::Class && !self.u.is_class(chosen) {
            true => {
                let any = self.u.class_ref("scala.Any");
                self.u.class_symbol(any).ok_or(Refusal::gap("a library without scala.Any"))
            }
            false => Ok(chosen),
        }
    }

    /// Finds the members of term `owner` named `name`, the types if `is_type` (dotty's `select`
    /// in `staticRef`): never empty, a new package where a package lacks a term name.
    fn static_member(
        &mut self,
        owner: SymbolId,
        name: &str,
        is_type: bool,
        is_package: bool,
    ) -> Fallible<Vec<SymbolId>> {
        let root = self.u.root();
        if owner == root && name == nme::EMPTY_PACKAGE && !is_type {
            return Ok(vec![self.empty_package()]);
        }
        let in_package = self.u.symbol(owner).kind == Kind::Package;
        let empty = Some(owner) == self.made.empty_package;
        let found: Vec<SymbolId> = if self.made.phantoms.values().any(|&p| p == owner) {
            Vec::new()
        } else if in_package {
            let pkg = if empty { root } else { owner };
            let decls = self.u.decls_named(pkg, name);
            let mut found: Vec<SymbolId> = decls
                .into_iter()
                .filter(|&d| self.u.symbol(d).kind.is_type() == is_type)
                .filter(|&d| match self.u.symbol(d).kind == Kind::Package {
                    true => !empty,
                    false => owner != root || is_type,
                })
                .filter(|&d| !is_package || self.u.symbol(d).owner == Some(pkg))
                .collect();
            if !is_package && (owner != root || is_type) {
                for m in self.package_object_members(pkg, name, is_type)? {
                    if !found.contains(&m) {
                        found.push(m);
                    }
                }
            }
            found
        } else {
            let class = match self.u.module_class(owner) {
                Some(c) => Some(c),
                None => {
                    let info = self.info(owner)?;
                    let info = self.u.widen(info);
                    self.u.class_symbol(info)
                }
            };
            match class {
                Some(c) => self.u.member_where(c, name, |u, m| u.symbol(m).kind.is_type() == is_type),
                None => Vec::new(),
            }
        };
        match found.is_empty() {
            false => Ok(found),
            true if in_package && !is_type && is_package => Err(MISSING_PACKAGE),
            true if in_package && !is_type => Ok(vec![self.missing_package(owner, name)]),
            true => Err(STUB),
        }
    }

    /// Finds the non-private members named `name` of the package objects of package `pkg`, the
    /// types if `is_type`, inherited ones too but not those of `Any`, `Matchable`, `Object` and
    /// `AnyVal` (dotty's `PackageClassDenotation.computeMembersNamed`).
    fn package_object_members(
        &mut self,
        pkg: SymbolId,
        name: &str,
        is_type: bool,
    ) -> Fallible<Vec<SymbolId>> {
        let defn = self.u.defn();
        let top = [Some(defn.any), Some(defn.matchable), Some(defn.object), defn.any_val];
        let mut found = Vec::new();
        for o in self.u.package_objects(pkg).map_err(|_| UNLOADED)? {
            found.extend(self.u.member_where(o, name, |u, m| {
                let s = u.symbol(m);
                s.kind.is_type() == is_type && !s.flags.has(PRIVATE) && !top.contains(&s.owner)
            }));
        }
        Ok(found)
    }

    /// The package `name` dotty's `missingHook` enters into package `owner` lacking it, the same
    /// for the rest of the expansion; it has no declarations and is entered nowhere.
    fn missing_package(&mut self, owner: SymbolId, name: &str) -> SymbolId {
        if let Some(&p) = self.made.phantoms.get(&(owner, name.to_owned())) {
            return p;
        }
        let p = local(&mut self.u, name, Kind::Package, owner, Flags::default());
        self.made.phantoms.insert((owner, name.to_owned()), p);
        p
    }

    /// Whether `s` is of the kind `asked`: a package, a class, an object or package, or a method.
    fn is_required(&self, s: SymbolId, asked: Required) -> bool {
        let kind = self.u.symbol(s).kind;
        match asked {
            Required::Package => kind == Kind::Package,
            Required::Class => self.u.is_class(s),
            Required::Module => kind == Kind::Package || self.u.is_module(s),
            Required::Method => kind == Kind::Def,
        }
    }
}
