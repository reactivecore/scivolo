// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreePickler.scala
//! References to symbols and named members (dotty's `NamedType` case of `pickleNewType`).

use super::sharing::{BY_NAME, LIBRARY_PACKAGE};
use super::{Refusal, TreePickler};
use crate::defn::type_ref;
use crate::tpd::TNodeId;
use tasty::tags::*;
use tasty::write::Name;
use tasty::{Flags, Kind, NameId, SymbolId, Type, TypeId};

/// The prefix of a reference: a type, the `this` of a package, or the companion object of a
/// Java class of the JDK, which holds its static members, by the `this` of its class.
#[derive(Clone, Copy)]
enum Prefix {
    Type(TypeId),
    PackageThis(SymbolId),
    JavaStatics(SymbolId),
}

impl TreePickler<'_> {
    /// Whether `s` is defined in the quote.
    pub fn is_defined_here(&self, s: SymbolId) -> bool {
        self.defs.contains_key(&s)
    }

    /// A reference to `s` through `prefix`, a member of a class or package without one through
    /// its owner's `this`.
    pub fn sym_ref(&mut self, prefix: Option<TypeId>, s: SymbolId) -> Result<(), Refusal> {
        let s = prefix.map_or(s, |p| self.reloaded_type_member(p, s));
        let sym = self.u.symbol(s);
        let (is_type, owner) = (sym.kind.is_type(), sym.owner);
        if sym.kind == Kind::Package {
            self.package_ref(s);
            return Ok(());
        }
        let owner_kind = owner.map(|o| (o, self.u.symbol(o).kind));
        let member = matches!(owner_kind, Some((_, Kind::Package | Kind::Class)));
        let root = self.u.root();
        let local = owner_kind.is_some_and(|(_, k)| k.is_term());
        let prefix = match (prefix, owner_kind) {
            (_, _) if local && self.file.is_some() && self.is_defined_here(s) => return self.direct_ref(s),
            (Some(p), _) if matches!(*self.u.ty(p), Type::Package(r) if r == root) => {
                Prefix::PackageThis(root)
            }
            (Some(p), _) => Prefix::Type(p),
            (None, _) if self.is_defined_here(s) && (self.file.is_none() || !member) => {
                return self.direct_ref(s);
            }
            (None, Some((o, _)))
                if self.parents_of == Some(o) && sym.flags.has(PARAMsetter) && !sym.name.ends_with("_=") =>
            {
                return self.direct_ref(s);
            }
            (None, Some((o, Kind::Package))) => Prefix::PackageThis(o),
            (None, Some((o, Kind::Class))) => {
                let class = type_ref(self.u, o);
                Prefix::Type(self.u.intern_type(Type::This(class)))
            }
            _ => return self.direct_ref(s),
        };
        let prefix = match prefix {
            Prefix::Type(p) => self.java_statics_ref(p, s),
            p => p,
        };
        if self.is_locally_defined(s) {
            self.byte(if is_type { TYPEREFsymbol } else { TERMREFsymbol });
            self.sym_addr(s);
            return self.prefix(prefix);
        }
        let owner = owner.ok_or("a reference to a symbol without owner")?;
        let shadowed = match prefix {
            Prefix::Type(p) if self.u.symbol(s).kind == Kind::Class => {
                let name = self.u.interned_name(s);
                self.u.resolve(p, name, true) != Some(s)
            }
            _ => false,
        };
        if self.u.symbol(s).flags.has(PRIVATE) || shadowed {
            let owner_ref = type_ref(self.u, owner);
            return self.with_length(if is_type { TYPEREFin } else { TERMREFin }, &mut |p| {
                p.signed_name(s, !is_type)?;
                p.prefix(prefix)?;
                p.ty(owner_ref, false)
            });
        }
        self.byte(if is_type { TYPEREF } else { TERMREF });
        match prefix {
            Prefix::Type(p) if !is_type => self.name_signed_from(p, s)?,
            _ => self.signed_name(s, !is_type)?,
        }
        self.prefix(prefix)
    }

    /// The member that type member `s` is in the class of path `prefix`, the one overriding it
    /// there if any (dotty's `NamedType.withPrefix` reloading a member whose info depends on the
    /// prefix).
    fn reloaded_type_member(&mut self, prefix: TypeId, s: SymbolId) -> SymbolId {
        let path = match *self.u.ty(prefix) {
            Type::Sym(Some(_), v) => self.u.symbol(v).kind.is_term(),
            t => matches!(t, Type::TermRef(..)),
        };
        if !path || self.u.symbol(s).kind != Kind::Type {
            return s;
        }
        let name = self.u.interned_name(s);
        let found = self.u.resolve(prefix, name, true);
        found.filter(|&r| self.u.symbol(r).kind == Kind::Type).unwrap_or(s)
    }

    /// Prefix `p` of static member `s` of a Java class, the class's `this` as the `this` of its
    /// companion object's class.
    fn java_statics_ref(&mut self, p: TypeId, s: SymbolId) -> Prefix {
        let Some(class) = self.u.this_of(p) else { return Prefix::Type(p) };
        let Some(c) = self.u.class_symbol(class) else { return Prefix::Type(p) };
        let java_static = self.u.symbol(s).flags.has(STATIC) && !self.u.is_module_class(c);
        if !java_static {
            return Prefix::Type(p);
        }
        let module_class = self.u.companion_module(c).and_then(|m| self.u.module_class(m));
        match module_class {
            Some(mc) => {
                let mc = type_ref(self.u, mc);
                Prefix::Type(self.u.intern_type(Type::This(mc)))
            }
            None => Prefix::JavaStatics(c),
        }
    }

    /// The modifier of `sym`'s access qualifier, if any, and `flags` without the ones it
    /// replaces (the `privateWithin` part of dotty's `pickleModifiers`): the value holding the tuple
    /// of `private[p] val (a, b) = …` stays `private` beside its qualifier.
    pub fn access_qualifier(&mut self, sym: SymbolId, flags: Flags) -> Result<Flags, Refusal> {
        let Some(q) = self.u.access_qualifier(sym) else { return Ok(flags) };
        self.byte(if flags.has(PROTECTED) { PROTECTEDqualified } else { PRIVATEqualified });
        if self.u.symbol(q).kind == Kind::Package {
            self.package_type_ref(q);
        } else {
            let class = type_ref(self.u, q);
            self.ty(class, false)?;
        }
        Ok(flags.without(PROTECTED))
    }

    /// Records the parameters of method `m` of clauses `clauses` by the binders of its type.
    pub fn method_params(&mut self, m: SymbolId, clauses: &[Vec<TNodeId>]) {
        let mut t = self.u.info(m);
        for clause in clauses {
            let (Type::Poly { binder, result, .. } | Type::Method { binder, result, .. }) = *self.u.ty(t)
            else {
                return;
            };
            self.method_binders.insert(binder, clause.iter().filter_map(|&p| self.tpd.sym(p)).collect());
            t = result;
        }
    }

    /// A reference without a prefix to a definition of the quote, by its address.
    pub fn direct_ref(&mut self, s: SymbolId) -> Result<(), Refusal> {
        self.byte(if self.u.symbol(s).kind.is_type() { TYPEREFdirect } else { TERMREFdirect });
        self.sym_addr(s);
        Ok(())
    }

    fn prefix(&mut self, prefix: Prefix) -> Result<(), Refusal> {
        match prefix {
            Prefix::Type(t) => self.ty(t, false),
            Prefix::PackageThis(p) => {
                self.package_this(p);
                Ok(())
            }
            Prefix::JavaStatics(c) => {
                let owner = self.u.symbol(c).owner.ok_or("a Java class without owner")?;
                self.byte(THIS);
                self.byte(TYPEREF);
                let name = Name::ObjectClass(Box::new(Name::utf8(&self.u.symbol(c).name.clone())));
                self.name(&name);
                self.prefix(Prefix::PackageThis(owner))
            }
        }
    }

    /// Pickles type `prefix.name`; a class file's reference, through the `this` of a package,
    /// shared as the reference to its symbol (dotty's `typeRef` of a class file's class).
    pub fn named_type(&mut self, prefix: TypeId, name: NameId, is_type: bool) -> Result<(), Refusal> {
        let package_this = self.u.this_of(prefix).is_some_and(|c| matches!(self.u.ty(c), Type::Package(_)));
        if self.keying {
            let package = !is_type && self.is_package_path(prefix, name);
            match (package, package_this) {
                (true, true) => self.byte(LIBRARY_PACKAGE),
                (false, false) if !self.is_package_ref(prefix) => self.byte(BY_NAME),
                _ => {}
            }
        }
        self.named_ref(prefix, name, is_type)
    }

    /// `prefix.name`, through the symbol it resolves to but a type of this run (a name designator).
    fn named_ref(&mut self, prefix: TypeId, name: NameId, is_type: bool) -> Result<(), Refusal> {
        if let Some(s) =
            self.u.resolve(prefix, name, is_type).filter(|&s| !is_type || !self.is_locally_defined(s))
        {
            return self.sym_ref(Some(prefix), s);
        }
        let info = (!is_type).then(|| {
            let opened = self.rec_this_opened(prefix);
            self.u.refinement_or_bound_named(opened, name)
        });
        if let Some(info) = info
            && info.is_none_or(|i| matches!(self.u.ty(i), Type::Method { .. } | Type::Poly { .. }))
        {
            return Err("an unresolved term reference, its signature not known".into());
        }
        self.byte(if is_type { TYPEREF } else { TERMREF });
        let name = Name::utf8(self.u.name(name));
        self.name(&name);
        self.ty(prefix, false)
    }
}
