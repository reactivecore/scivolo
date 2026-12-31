//! The texts of types in error messages and `implicitNotFound` texts, as dotty's show them.

use super::Typer;
use super::shown_types::{MAX_ONE_LINE, is_concrete_part};
use tasty::tags::OBJECT;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// `t` as dotty's messages show it with `show_user`, if each part of it is concrete, an abstract
    /// type (`p.O.T` of `type T[X]`) or a wildcard (`?`, `? <: Hi`) and a class or type in a package or through objects from one, and
    /// it is not a singleton.
    pub fn message_text(&mut self, t: TypeId) -> Option<String> {
        self.message_text_named(t, false, false)
    }

    /// Shows `t` as dotty's `MissingImplicitArgument` does: as `message_text`, also the type
    /// parameters of methods (`Show[R]`); `None` if two of those in it share a name.
    pub fn given_text(&mut self, t: TypeId) -> Option<String> {
        let params = self.type_parts(t).into_iter().filter(|&p| self.is_method_type_param(p));
        let params: Vec<SymbolId> =
            params.collect::<Vec<_>>().into_iter().filter_map(|p| self.u.sym_of(p)).collect();
        if !self.named_apart(&params) {
            return None;
        }
        self.message_text_named(t, false, true)
    }

    /// Shows types `types` as dotty's `implicitNotFound` texts do: as `message_text`, also
    /// classes local to a method, value or class (`Unknown`, `A.this.B`, `a.B`) and type
    /// parameters; `None` if two of the classes or types shown are distinct and share a name, which
    /// dotty marks `Box²`.
    pub fn local_message_texts(&mut self, types: &[TypeId]) -> Option<Vec<String>> {
        let texts =
            types.iter().map(|&t| self.message_text_named(t, true, true)).collect::<Option<Vec<_>>>()?;
        let mut shown: Vec<SymbolId> = Vec::new();
        for &t in types {
            for part in self.type_parts(t) {
                shown.extend(self.named_symbol(part));
            }
        }
        self.named_apart(&shown).then_some(texts)
    }

    /// Tells whether no two distinct symbols of `shown` share a name.
    fn named_apart(&self, shown: &[SymbolId]) -> bool {
        let name = |s: SymbolId| &self.u.symbol(s).name;
        shown.iter().enumerate().all(|(i, &s)| shown[..i].iter().all(|&o| o == s || name(o) != name(s)))
    }

    /// `message_text`, with classes local to a method, value or class and type parameters of
    /// classes if `local` and type parameters of methods if `params`.
    fn message_text_named(&mut self, t: TypeId, local: bool, params: bool) -> Option<String> {
        if matches!(self.u.ty(t), Type::This(_) | Type::TermRef(..)) || self.term_symbol(t).is_some() {
            return None;
        }
        let mut wildcard = false;
        for part in self.type_parts(t) {
            if params && self.is_method_type_param(part) || local && self.is_type_param(part) {
                continue;
            }
            let singleton = matches!(self.u.ty(part), Type::Constant(..) | Type::Str(_));
            let combined = matches!(self.u.ty(part), Type::And(..) | Type::Or(..));
            let bounds = matches!(self.u.ty(part), Type::Bounds(..));
            wildcard |= bounds;
            let concrete =
                combined || bounds || is_concrete_part(self.u, part) || self.is_abstract_member(part);
            if singleton || !concrete || !self.named_in_message(part, local) {
                return None;
            }
        }
        let text = self.u.show_user(t);
        let plain = wildcard || !text.replace("?=>", "").contains(['<', '?']);
        (plain && text.len() <= MAX_ONE_LINE).then_some(text)
    }

    /// Whether `part` refers to a type parameter.
    fn is_type_param(&mut self, part: TypeId) -> bool {
        self.named_symbol(part).is_some_and(|s| self.u.symbol(s).kind == Kind::TypeParam)
    }

    /// Whether `part` refers to an abstract type member, not opaque.
    fn is_abstract_member(&mut self, part: TypeId) -> bool {
        let sym = match *self.u.ty(part) {
            Type::Sym(_, s) => Some(s),
            Type::TypeRef(p, n) => self.u.resolve(p, n, true),
            _ => None,
        };
        sym.is_some_and(|s| self.u.symbol(s).kind == Kind::Type && !self.u.symbol(s).is_opaque())
    }

    /// Whether type reference `part` is to a class or type owned by a package or through objects
    /// by one, also as a member of such an object it inherits (`O.T` of `object O extends N`), or
    /// to another symbol.
    pub fn statically_named(&mut self, part: TypeId) -> bool {
        self.named_in_message(part, false)
    }

    /// `statically_named`, also true for a class or type owned by a method or value, or by a class
    /// as `C.this.D`, directly or through objects and classes, if `local`.
    fn named_in_message(&mut self, part: TypeId, local: bool) -> bool {
        let sym = match *self.u.ty(part) {
            Type::Sym(_, s) => s,
            Type::TypeRef(p, n) => match self.u.resolve(p, n, true) {
                Some(s) => s,
                None => return false,
            },
            _ => return true,
        };
        if !matches!(self.u.symbol(sym).kind, Kind::Class | Kind::Type) {
            return true;
        }
        let prefix = match *self.u.ty(part) {
            Type::Sym(p, _) => p,
            Type::TypeRef(p, _) => Some(p),
            _ => None,
        };
        let object = prefix
            .filter(|&p| !matches!(self.u.ty(p), Type::This(_) | Type::NoPrefix))
            .and_then(|p| self.prefix_object_class(p));
        let projected = object.is_none()
            && prefix.is_some_and(|p| !matches!(self.u.ty(p), Type::This(_) | Type::NoPrefix));
        let mut owner = object.or(self.u.symbol(sym).owner);
        while let Some(o) = owner {
            let s = self.u.symbol(o);
            match s.kind {
                Kind::Package => return true,
                Kind::Class if s.flags.has(OBJECT) => owner = s.owner,
                Kind::Class if local && !projected => owner = s.owner,
                kind => return local && kind.is_term(),
            }
        }
        false
    }

    /// The class, type or type parameter that type reference `part` refers to; `None` for another
    /// part or symbol.
    fn named_symbol(&mut self, part: TypeId) -> Option<SymbolId> {
        let sym = match *self.u.ty(part) {
            Type::Sym(_, s) => s,
            Type::TypeRef(p, n) => self.u.resolve(p, n, true)?,
            _ => return None,
        };
        matches!(self.u.symbol(sym).kind, Kind::Class | Kind::Type | Kind::TypeParam).then_some(sym)
    }
}
