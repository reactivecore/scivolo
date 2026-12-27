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
use names::{name_kinds, nme};
use tasty::tags::{ARTIFACT, INLINE, LOCAL, OPAQUE, PRIVATE, PROTECTED, SYNTHETIC};
use tasty::{ClassOrigin, Flags, Kind, NameKind, Symbol, SymbolId, Universe};

impl Host {
    /// The declarations of kind `what` (`methods`, `fields`, `types`, `memberType` for the types
    /// but object classes, `all`), named as after a `\0` in it if given, of class `s`, or of the
    /// class a type `s` stands for or is bounded by, or of the class of value `s`'s type, as an
    /// object's class (dotty's `unforcedDecls`), in `in_run_order`, a constructor proxy object's
    /// class with its `apply` methods; as `package_declared` of a package; refused as
    /// `completed` refuses.
    pub fn declared(&mut self, s: SymbolId, what: String) -> Fallible<Vec<Seen>> {
        self.completed(s)?;
        let (what, name) = what.split_once('\0').unwrap_or((&what, ""));
        if self.u.symbol(s).kind == Kind::Package {
            return self.package_declared(s, what, name);
        }
        let class = match self.u.is_class(s) {
            true => Some(s),
            false => {
                let opaque = self.u.symbol(s).flags.has(OPAQUE).then(|| self.u.opaque_rhs(s)).flatten();
                let info = opaque.unwrap_or_else(|| self.u.info(s));
                let info = self.u.lambda(info).map_or(info, |l| l.result);
                self.u.class_symbol(info)
            }
        };
        let mut decls = class.map(|c| self.in_run_order(c)).unwrap_or_default();
        if let Some(c) = class {
            self.known(c)?;
            if let Some(proxied) = self.proxied_class(c) {
                let constructors = self.u.decls_named(proxied, nme::CONSTRUCTOR);
                self.known_all(&constructors)?;
            }
            decls.extend(self.constructor_companions(c));
            decls.extend(self.proxy_applies(c));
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

    /// Lists the declarations of class `c` in the order dotty enters them while it compiles `c`,
    /// with its super accessors last, which dotty's `PostTyper` enters after the others: those
    /// pickling made for a class of the run, those of a class an earlier run of the suspended
    /// files compiled moved there.
    fn in_run_order(&self, c: SymbolId) -> Vec<SymbolId> {
        let mut decls = self.u.symbol(c).decls.clone();
        if self.u.class_origin(c) != Some(ClassOrigin::EarlierRun) {
            decls.extend_from_slice(self.u.super_accessors(c));
            return decls;
        }
        let is_accessor = |&d: &SymbolId| {
            let s = self.u.symbol(d);
            s.kind == Kind::Def && s.flags.has(ARTIFACT) && name_kinds::is_super_accessor(&s.name)
        };
        let (accessors, others): (Vec<_>, Vec<_>) = decls.into_iter().partition(is_accessor);
        others.into_iter().chain(accessors).collect()
    }

    /// Finds the `apply` methods of `c` if it is the class of a constructor proxy object, one for
    /// each constructor of the proxied class (dotty's `addConstructorApplies`).
    fn proxy_applies(&mut self, c: SymbolId) -> Vec<SymbolId> {
        let Some(class) = self.proxied_class(c) else { return Vec::new() };
        self.u.proxy_applies(c, |u| {
            let constructors = u.decls_named(class, nme::CONSTRUCTOR);
            let apply = |u: &mut Universe, constructor: SymbolId| {
                let access = u.symbol(constructor).flags;
                let mut flags = Flags::default().with(SYNTHETIC).with(INLINE);
                for tag in [PRIVATE, PROTECTED, LOCAL].into_iter().filter(|&t| access.has(t)) {
                    flags = flags.with(tag);
                }
                let (target, decls, tree, is_extern) = (None, Vec::new(), None, false);
                let (name, kind, owner, name_kind) =
                    (nme::APPLY.to_owned(), Kind::Def, Some(c), NameKind::Simple);
                let s =
                    u.define(Symbol { name, kind, owner, flags, target, is_extern, name_kind, decls, tree });
                u.unenter(s);
                let info = u.info(constructor);
                let info = typer::effective_constructor_info(u, constructor, info, None);
                u.set_info(s, info);
                s
            };
            constructors.into_iter().map(|k| apply(u, k)).collect()
        })
    }

    /// Determines whether `s` is a constructor proxy object, its class or an `apply` of it.
    pub fn is_constructor_proxy(&mut self, s: SymbolId) -> bool {
        self.proxied(s).is_some()
    }

    /// Finds the class that constructor proxy object or object class `s` stands for, or the
    /// constructor that its `apply` method `s` does.
    pub fn proxied(&mut self, s: SymbolId) -> Option<SymbolId> {
        let class = match self.u.symbol(s).kind {
            Kind::Class => Some(s),
            Kind::Val => self.u.module_class(s),
            _ => self.u.symbol(s).owner,
        }?;
        let proxied = self.proxied_class(class)?;
        if self.u.symbol(s).kind != Kind::Def {
            return Some(proxied);
        }
        let apply = self.proxy_applies(class).iter().position(|&a| a == s)?;
        self.u.decls_named(proxied, nme::CONSTRUCTOR).get(apply).copied()
    }

    /// Finds the class whose constructor proxy object has class `c`.
    pub fn proxied_class(&mut self, c: SymbolId) -> Option<SymbolId> {
        let sym = self.u.symbol(c);
        if !self.u.is_module_class(c) || !sym.flags.has(SYNTHETIC) {
            return None;
        }
        let (name, owner) = (sym.name.strip_suffix('$')?.to_owned(), sym.owner?);
        let classes = self.u.decls_named(owner, &name);
        let class = classes.into_iter().find(|&k| self.u.is_class(k) && !self.u.is_module_class(k))?;
        let module = self.reflect().constructor_proxy(class)?;
        (self.u.module_class(module) == Some(c)).then_some(class)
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
