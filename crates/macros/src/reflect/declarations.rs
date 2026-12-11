// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The declarations of classes by kind (`Symbol.declaredMethods`, `declaredFields`,
//! `declaredTypes` and their single forms), type members, and the static classes, methods and
//! packages `Symbol.requiredClass` and its siblings look up.

use super::static_ref::Required;
use super::{Fallible, Refusal};
use crate::host::Host;
use names::nme;
use tasty::{Kind, SymbolId};

impl Host {
    /// The declarations of kind `what` (`methods`, `fields`, `types`, `all`), named as after a
    /// `\0` in it if given, of class `s`, or of the class a type `s` stands for or is bounded by
    /// (dotty's `typeRef.decls`); refused as `completed` refuses.
    pub fn declared(&mut self, s: SymbolId, what: String) -> Fallible<Vec<SymbolId>> {
        self.completed(s)?;
        self.not_package(s)?;
        let (what, name) = what.split_once('\0').unwrap_or((&what, ""));
        let class = match self.u.symbol(s).kind.is_type() && !self.u.is_class(s) {
            true => {
                let info = self.u.info(s);
                self.u.class_symbol(info)
            }
            false => Some(s).filter(|&c| self.u.is_class(c)),
        };
        let mut decls = class.map(|c| self.u.symbol(c).decls.clone()).unwrap_or_default();
        if let Some(c) = class {
            decls.extend(self.constructor_companions(c));
        }
        let found = decls
            .into_iter()
            .filter(|&d| self.is_declared(d, what) && (name.is_empty() || self.u.symbol(d).name == name));
        Ok(found.collect())
    }

    /// Finds the constructor companions dotty enters into class `c`: the constructor proxy object
    /// and its class of each member class that gets one and whose name no term of `c` or its base
    /// classes has (dotty's `addConstructorProxies`), as `Option`'s `WithFilter` and `WithFilter$`
    /// for `class WithFilter`. They are not entered into `c`; `Symbol.companionModule` of the
    /// class gives the same object.
    fn constructor_companions(&mut self, c: SymbolId) -> Vec<SymbolId> {
        let mut found = Vec::new();
        for m in self.u.symbol(c).decls.clone() {
            if self.u.symbol(m).kind != Kind::Class {
                continue;
            }
            let name = self.u.symbol(m).name.clone();
            let bases = self.u.linearization(c);
            let terms = bases.into_iter().flat_map(|b| self.u.decls_named(b, &name)).collect::<Vec<_>>();
            if terms.into_iter().any(|d| self.u.symbol(d).kind.is_term()) {
                continue;
            }
            let Some(module) = self.reflect().constructor_proxy(m) else { continue };
            found.push(module);
            found.extend(self.u.module_class(module));
        }
        found
    }

    pub fn required_class(&mut self, name: String) -> Fallible<SymbolId> {
        self.required(&name, Required::Class)
    }

    pub fn required_method(&mut self, full: String) -> Fallible<SymbolId> {
        let (class, name) = full.rsplit_once('.').ok_or("Symbol.requiredMethod of a name without a class")?;
        let c = match self.package_object_value(class) {
            Some(v) => {
                let t = self.u.info(v);
                let t = self.u.widen(t);
                self.u.class_symbol(t)
            }
            None => {
                let c = self.u.class_ref(class);
                self.u.class_symbol(c)
            }
        };
        let c = c.ok_or("Symbol.requiredMethod in a class the frontend lacks")?;
        let methods = self.u.member_where(c, name, |u, m| u.symbol(m).kind == Kind::Def);
        methods.first().copied().ok_or(Refusal::gap("Symbol.requiredMethod of a method the frontend lacks"))
    }

    pub fn required_package(&mut self, name: String) -> Fallible<SymbolId> {
        self.required(&name, Required::Package)
    }

    /// `Symbol.typeMember`, refused as `completed` refuses.
    pub fn type_member(&mut self, s: SymbolId, name: String) -> Fallible<Option<SymbolId>> {
        self.completed(s)?;
        self.not_package(s)?;
        let found = match self.u.is_class(s) {
            true => self.u.member_where(s, &name, |u, m| u.symbol(m).kind.is_type()),
            false => Vec::new(),
        };
        Ok(found.first().copied())
    }

    /// The value named `full` of the package object of its package, if there is one.
    fn package_object_value(&mut self, full: &str) -> Option<SymbolId> {
        let (pkg, name) = full.rsplit_once('.')?;
        let p = self.u.package(pkg)?;
        let objects = self.u.decls_named(p, "package");
        let object =
            objects.into_iter().find(|&d| self.u.is_module(d)).and_then(|m| self.u.module_class(m))?;
        let vals = self.u.decls_named(object, name);
        vals.into_iter().find(|&v| self.u.symbol(v).kind == Kind::Val)
    }

    /// Refuses `s` if it is a package: the declarations and members of packages are not listed.
    pub fn not_package(&self, s: SymbolId) -> Fallible<()> {
        match self.u.symbol(s).kind == Kind::Package {
            true => Err(Refusal::gap("the declarations or members of a package")),
            false => Ok(()),
        }
    }

    /// Whether declaration `d` is of kind `what`: a method other than a constructor, a field,
    /// a type, or any of them; never a local dummy.
    fn is_declared(&self, d: SymbolId, what: &str) -> bool {
        let s = self.u.symbol(d);
        if s.name.starts_with(nme::LOCAL_DUMMY_PREFIX) {
            return false;
        }
        match what {
            "methods" => s.kind == Kind::Def && s.name != nme::CONSTRUCTOR,
            "fields" => s.kind.is_term() && s.kind != Kind::Def,
            "types" => s.kind.is_type(),
            _ => true,
        }
    }
}
