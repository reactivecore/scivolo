// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/TypeOps.scala

use super::{SemanticTypes, Translated, Unsupported, case_of, field};
use crate::semanticdb::proto::Message;
use tasty::{Kind, SymbolId, Type, TypeId};

impl SemanticTypes<'_> {
    /// Translates the reference to `sym` with prefix `prefix`: a `TypeRef` to a type symbol, a
    /// `SingleType` to a term or package, without the prefix if it is trivial.
    pub(super) fn reference(&mut self, prefix: Option<TypeId>, sym: SymbolId) -> Translated {
        let spre = match prefix {
            Some(p) if !self.is_trivial_prefix(p, sym) => self.prefix(p)?,
            _ => None,
        };
        let name = self.names.name(self.u, sym, None);
        let mut body = Message::default();
        body.optional(field::FIRST, spre.as_ref());
        body.string(field::SECOND, &name);
        let case = if self.u.is_type_symbol(sym) { field::TYPE_REF } else { field::SINGLE };
        Ok(Some(case_of(case, &body)))
    }

    /// Translates a `TypeRef` or `TermRef` `t` by the symbol it resolves to; refuses one that
    /// resolves to none, as a member of a refinement.
    pub(super) fn unresolved(&mut self, t: TypeId) -> Translated {
        let (Type::TypeRef(prefix, _) | Type::TermRef(prefix, _)) = *self.u.ty(t) else {
            return Err(Unsupported);
        };
        let Some(sym) = self.u.resolve_ref(t) else { return Err(Unsupported) };
        self.reference(Some(prefix), sym)
    }

    /// Translates the `this` of the class `class` refers to as a `ThisType`.
    pub(super) fn this_type(&mut self, class: TypeId) -> Message {
        let mut body = Message::default();
        if let Some(c) = self.this_symbol(class) {
            body.string(field::FIRST, &self.names.name(self.u, c, None));
        }
        case_of(field::THIS, &body)
    }

    /// Translates `C.super[P]` as a `SuperType` of `P`'s class, with an empty prefix as dotty's
    /// translation of `C`'s class info.
    pub(super) fn super_type(&mut self, _this: TypeId, parent: TypeId) -> Translated {
        let mut body = Message::default();
        if let Some(p) = self.u.class_symbol(parent) {
            body.string(field::SECOND, &self.names.name(self.u, p, None));
        }
        Ok(Some(case_of(field::SUPER, &body)))
    }

    /// Translates prefix `p` that is not trivial; refuses a package, whose form in dotty's type
    /// depends on how it was written.
    fn prefix(&mut self, p: TypeId) -> Translated {
        match self.u.ty(p) {
            Type::Package(_) | Type::PackageName(_) => Err(Unsupported),
            _ => self.translate(p),
        }
    }

    /// Determines whether prefix `p` of a reference to `sym` is the `this` of `sym`'s owner
    /// (dotty's `hasTrivialPrefix`).
    fn is_trivial_prefix(&mut self, p: TypeId, sym: SymbolId) -> bool {
        let Some(owner) = self.u.symbol(sym).owner else { return false };
        self.is_this_of(p, owner)
    }

    /// Determines whether path `p` is the `this` of `owner`: no prefix, the owner's `this`, the
    /// owner package or the package of an owner package object, or the path of the object whose
    /// class `owner` is, if it is static or its prefix is the `this` of the class's owner
    /// (dotty's `=:=` of `compareThis`).
    fn is_this_of(&mut self, p: TypeId, owner: SymbolId) -> bool {
        let (prefix, m) = match *self.u.ty(p) {
            Type::NoPrefix => return true,
            Type::This(c) => return self.this_symbol(c) == Some(owner),
            Type::Package(q) => (None, Some(q)),
            Type::Sym(prefix, q) => (prefix, Some(q)),
            Type::TermRef(prefix, _) => (Some(prefix), self.u.resolve_ref(p)),
            _ => return false,
        };
        let Some(m) = m else { return false };
        if self.u.symbol(m).kind == Kind::Package {
            return m == owner || self.u.is_package_object(owner) && self.u.symbol(owner).owner == Some(m);
        }
        if !self.u.is_module(m) || self.u.module_class(m) != Some(owner) {
            return false;
        }
        if self.u.is_static_owner(owner) {
            return true;
        }
        let class_owner = self.u.symbol(owner).owner;
        match (prefix, class_owner) {
            (None, _) => true,
            (Some(prefix), Some(class_owner)) => self.is_this_of(prefix, class_owner),
            (Some(_), None) => false,
        }
    }

    /// Determines the class or package whose `this` `This(c)` is.
    fn this_symbol(&mut self, c: TypeId) -> Option<SymbolId> {
        match *self.u.ty(c) {
            Type::Package(p) => Some(p),
            _ => self.u.class_symbol(c),
        }
    }
}

/// Appends `args` to the type arguments of `reference` if it is a `TypeRef`, else `Type.Empty`.
pub fn with_arguments(reference: Message, args: &[Message]) -> Option<Message> {
    let mut out = reference.only_field(field::TYPE_REF)?;
    args.iter().for_each(|a| out.message(field::THIRD, a));
    Some(case_of(field::TYPE_REF, &out))
}
