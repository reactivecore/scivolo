// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The declarations of classes by kind (`Symbol.declaredMethods`, `declaredFields`,
//! `declaredTypes` and their single forms), type members, and the static classes, methods and
//! packages `Symbol.requiredClass` and its siblings look up.

use super::Fallible;
use super::package_members::LISTED;
use super::package_values::Seen;
use super::static_ref::Required;
use crate::host::Host;
use names::nme;
use tasty::{Kind, SymbolId};

impl Host {
    /// The declarations of kind `what` (`methods`, `fields`, `types`, `memberType` for the types
    /// but object classes, `all`), named as after a `\0` in it if given, of class `s`, or of the
    /// class a type `s` stands for or is bounded by (dotty's `typeRef.decls`), as
    /// `package_declared` of a package; refused as `completed` refuses.
    pub fn declared(&mut self, s: SymbolId, what: String) -> Fallible<Vec<Seen>> {
        self.completed(s)?;
        let (what, name) = what.split_once('\0').unwrap_or((&what, ""));
        if self.u.symbol(s).kind == Kind::Package {
            return self.package_declared(s, what, name);
        }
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
        Ok(found.map(|sym| Seen { sym, package_value: false }).collect())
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

    /// Looks up `Symbol.requiredMethod(name)` as dotty's `staticRef(name).requiredSymbol` with
    /// `_.is(Method)`: `scala.Predef.identity` is a member of object `Predef`.
    pub fn required_method(&mut self, name: String) -> Fallible<Seen> {
        self.required_term(&name, Required::Method)
    }

    pub fn required_package(&mut self, name: String) -> Fallible<SymbolId> {
        self.required(&name, Required::Package)
    }

    /// `Symbol.typeMember`: the type member `members_by_name` gives of the class `lookup_class`
    /// gives for `s`, never an object class, whose name dotty derives from the object's; as
    /// `package_type_member` of a package; refused as `completed` and `lookup_class` refuse.
    pub fn type_member(&mut self, s: SymbolId, name: String) -> Fallible<Option<SymbolId>> {
        self.completed(s)?;
        if self.u.symbol(s).kind == Kind::Package {
            return self.package_type_member(s, &name);
        }
        let Some(c) = self.lookup_class(s)? else { return Ok(None) };
        let found = self.members_by_name(c, &name, true)?;
        Ok(found.first().copied().filter(|&m| !self.u.is_module_class(m)))
    }

    /// Refuses `s` if it is a package: the members of packages are not listed.
    pub fn not_package(&self, s: SymbolId) -> Fallible<()> {
        match self.u.symbol(s).kind == Kind::Package {
            true => Err(LISTED),
            false => Ok(()),
        }
    }

    /// Whether declaration `d` is of kind `what`: a method other than a constructor, a field,
    /// a type, a type but an object class, or any of them; never a local dummy.
    fn is_declared(&self, d: SymbolId, what: &str) -> bool {
        let s = self.u.symbol(d);
        if s.name.starts_with(nme::LOCAL_DUMMY_PREFIX) {
            return false;
        }
        match what {
            "methods" => s.kind == Kind::Def && s.name != nme::CONSTRUCTOR,
            "fields" => s.kind.is_term() && s.kind != Kind::Def,
            "types" => s.kind.is_type(),
            "memberType" => s.kind.is_type() && !self.u.is_module_class(d),
            _ => true,
        }
    }
}
