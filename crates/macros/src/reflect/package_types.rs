// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The types dotty has for a package beside the one the frontend has, `Type::Package`: the
//! references to its class and its value and its `this`, which the host numbers apart and answers
//! the operations on.

use super::encode::Encode;
use super::package_values::Seen;
use super::{Answer, Fallible, Refusal};
use crate::host::Host;
use tasty::{Kind, SymbolId, Type, TypeId};

/// The refusal of another operation on a type reference to a package.
pub const PACKAGE_TYPE_REF: Refusal = Refusal::gap("this operation on Symbol.typeRef of a package");

/// The refusal of taking a type reference to a package value apart, where dotty's
/// `TypeRef.unapply` throws.
const VALUE_TYPE_REF: Refusal = Refusal::gap("TypeRef.unapply of Symbol.typeRef of a package value");

/// The refusal of `TypeRepr.widen` where dotty answers the package's `ClassInfo`.
const CLASS_INFO: Refusal = Refusal::gap("TypeRepr.widen of Symbol.termRef of a package class");

/// How a type names a package: by its class or its value, through which prefix.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// `TypeRef(owner.this, class)`, `Symbol.typeRef` of the class.
    ClassRef,
    /// `TypeRef(NoPrefix, class)`, of which the package's `this` is made.
    BareClassRef,
    /// `TypeRef(owner.this, value)`, `Symbol.typeRef` of the value.
    ValueTypeRef,
    /// `TermRef(owner.this, class)`, `Symbol.termRef` of the class.
    ClassTermRef,
    /// `TermRef(owner.this, value)`, `Symbol.termRef` of the value: the frontend's path.
    ValueTermRef,
    /// `ThisType(TypeRef(NoPrefix, class))`.
    This,
    /// `TermRef(TermRef(NoPrefix, owner), value)`, the type of `Ref(value)`.
    Ref,
    /// `TermRef(NoPrefix, value)`, the prefix of `Ref`.
    BareRef,
}

/// A type of a package.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PackageType {
    pub package: SymbolId,
    pub form: Form,
}

impl PackageType {
    /// Determines whether the operations not answered here take it as the package's path.
    pub fn is_path(self) -> bool {
        !matches!(self.form, Form::ClassRef | Form::BareClassRef | Form::ValueTypeRef)
    }

    /// Determines its kind as `Host::type_kind` numbers them.
    fn type_kind(self) -> i32 {
        match self.form {
            Form::ClassRef | Form::BareClassRef | Form::ValueTypeRef => 1,
            Form::ClassTermRef | Form::ValueTermRef | Form::Ref | Form::BareRef => 2,
            Form::This => 10,
        }
    }
}

impl Host {
    /// Numbers type `form` of `package`, with the number it already has if it has one.
    pub fn package_type_number(&mut self, package: SymbolId, form: Form) -> i32 {
        let form = match (form, self.package_owner(package)) {
            (Form::ClassRef, None) => Form::BareClassRef,
            (Form::Ref, None) => Form::BareRef,
            _ => form,
        };
        let t = match form {
            Form::This => self.package_this_of(package),
            Form::BareClassRef => self.u.intern_type(Type::Sym(None, package)),
            Form::ValueTermRef => self.u.intern_type(Type::Package(package)),
            _ => return self.package_type_apart(PackageType { package, form }),
        };
        self.add_type(t) as i32
    }

    fn package_type_apart(&mut self, t: PackageType) -> i32 {
        if let Some((&n, _)) = self.package_types.iter().find(|&(_, &known)| known == t) {
            return n as i32;
        }
        let path = self.u.intern_type(Type::Package(t.package));
        let n = self.add_type_apart(path);
        self.package_types.insert(n, t);
        n as i32
    }

    /// Finds the package type numbered `n`: one numbered apart, or a package's path, its `this` or
    /// the type inside that.
    fn package_type(&self, n: i32) -> Option<PackageType> {
        let n = u32::try_from(n).ok()?;
        if let Some(&t) = self.package_types.get(&n) {
            return Some(t);
        }
        let t = self.numbered(n).ok()?;
        let form = match *self.u.ty(t) {
            Type::This(_) => Form::This,
            Type::Sym(..) => Form::BareClassRef,
            Type::Package(_) => Form::ValueTermRef,
            _ => return None,
        };
        self.package_of_type(t).map(|package| PackageType { package, form })
    }

    /// Finds the package type `t` is the path, the `this` or the class of.
    pub fn package_of_type(&self, t: TypeId) -> Option<SymbolId> {
        let p = match *self.u.ty(t) {
            Type::This(c) => return self.package_of_type(c),
            Type::Sym(_, p) | Type::Package(p) => p,
            _ => return None,
        };
        (self.u.symbol(p).kind == Kind::Package).then_some(p)
    }

    /// Answers operation `op` on `args` if its argument is a package type; `None` for another
    /// argument, or an operation left to the package's path or refused.
    pub fn on_package_type(&mut self, op: &str, args: &[i32]) -> Option<Answer> {
        let &[n] = args else { return None };
        let t = self.package_type(n)?;
        let (package, form) = (t.package, t.form);
        let value = Seen { sym: package, package_value: true };
        let class = Seen { sym: self.package_class_of(package), package_value: false };
        let mut out = (Vec::new(), None);
        let put = match op {
            "typeKind" => t.type_kind().put(self, &mut out),
            "typeParts" | "showTypeStructure" if form == Form::ValueTypeRef => Err(VALUE_TYPE_REF),
            "typeParts" => match self.package_prefix(t) {
                Some(p) => self.package_type_number(p.package, p.form).put(self, &mut out),
                None => self.u.intern_type(Type::NoPrefix).put(self, &mut out),
            },
            "typeName" if form != Form::This => self.name(package).put(self, &mut out),
            "typeSymbol" if form == Form::ValueTypeRef => value.put(self, &mut out),
            "typeSymbol" | "classSymbol" | "baseClasses" => class.put(self, &mut out),
            "termSymbol" => match form {
                Form::ClassRef | Form::BareClassRef | Form::ValueTypeRef => (-1).put(self, &mut out),
                Form::ClassTermRef => class.put(self, &mut out),
                _ => value.put(self, &mut out),
            },
            "isSingleton" => t.is_path().put(self, &mut out),
            "widen" if form == Form::ClassTermRef => Err(CLASS_INFO),
            "widen" if t.is_path() => self.package_type_number(class.sym, Form::ClassRef).put(self, &mut out),
            "widen" | "dealias" | "dealiasKeepOpaques" | "simplified" => n.put(self, &mut out),
            "typeArgs" => Ok(()),
            "typeIdentity" => self.package_type_identity(t).put(self, &mut out),
            "showType" => self.shown_package(t, false).put(self, &mut out),
            "showTypeAnsi" => self.shown_package(t, true).put(self, &mut out),
            "showTypeShort" => self.name(package).put(self, &mut out),
            "showTypeStructure" => self.package_text(t, true).put(self, &mut out),
            "typeString" => self.package_text(t, false).put(self, &mut out),
            _ => return None,
        };
        Some(put.map(|()| out))
    }

    /// Determines the number by which `t` is compared with `==`: one for the type and the term
    /// reference of the same prefix and symbol, which dotty's `NamedType.equals` takes as equal.
    fn package_type_identity(&mut self, t: PackageType) -> Fallible<i32> {
        let form = match (t.form, self.package_owner(t.package)) {
            (Form::ValueTypeRef | Form::BareRef, None) => Form::ValueTermRef,
            (Form::ValueTypeRef, _) => Form::ValueTermRef,
            (Form::ClassTermRef, _) => Form::ClassRef,
            (form, _) => form,
        };
        let n = self.package_type_number(t.package, form);
        match self.package_types.contains_key(&(n as u32)) {
            true => Ok(-2 - n),
            false => Ok(self.numbered(n as u32)?.0 as i32),
        }
    }

    /// Determines the package that has `p` as a member, none for the root.
    pub fn package_owner(&self, p: SymbolId) -> Option<SymbolId> {
        self.u.symbol(p).owner.filter(|_| p != self.u.root() && !self.is_root_package(p))
    }

    /// Determines the class of package value `p`: `<root>` of `_root_`.
    fn package_class_of(&self, p: SymbolId) -> SymbolId {
        if self.is_root_package(p) { self.u.root() } else { p }
    }

    /// Determines the type `t` is made of, none where that is `NoPrefix`.
    pub fn package_prefix(&self, t: PackageType) -> Option<PackageType> {
        let owner = self.package_owner(t.package);
        match t.form {
            Form::This => Some(PackageType { package: t.package, form: Form::BareClassRef }),
            Form::Ref => owner.map(|package| PackageType { package, form: Form::BareRef }),
            Form::BareRef | Form::BareClassRef => None,
            _ => owner.map(|package| PackageType { package, form: Form::This }),
        }
    }
}
