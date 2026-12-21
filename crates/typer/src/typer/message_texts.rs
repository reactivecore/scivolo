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
        self.message_text_named(t, false)
    }

    /// Shows types `types` as dotty's `implicitNotFound` texts do: as `message_text`, also
    /// classes local to a method or value (`Unknown`, `A.this.B`, `a.B`); `None` if two of the
    /// classes or types shown are distinct and share a name, which dotty marks `Box²`.
    pub fn local_message_texts(&mut self, types: &[TypeId]) -> Option<Vec<String>> {
        let texts = types.iter().map(|&t| self.message_text_named(t, true)).collect::<Option<Vec<_>>>()?;
        let mut shown: Vec<SymbolId> = Vec::new();
        for &t in types {
            for part in self.type_parts(t) {
                let Some(s) = self.named_symbol(part) else { continue };
                let name = &self.u.symbol(s).name;
                if shown.iter().any(|&o| o != s && self.u.symbol(o).name == *name) {
                    return None;
                }
                shown.push(s);
            }
        }
        Some(texts)
    }

    /// `message_text`, with classes local to a method or value if `local`.
    fn message_text_named(&mut self, t: TypeId, local: bool) -> Option<String> {
        if matches!(self.u.ty(t), Type::This(_) | Type::TermRef(..)) || self.term_symbol(t).is_some() {
            return None;
        }
        let mut wildcard = false;
        for part in self.type_parts(t) {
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

    /// `statically_named`, also true for a class or type owned by a method or value, directly or
    /// through objects, or through classes as `C.this.D`, if `local`.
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
        let projected = prefix.is_some_and(|p| !matches!(self.u.ty(p), Type::This(_) | Type::NoPrefix));
        let mut through_class = false;
        let object = prefix
            .filter(|&p| !matches!(self.u.ty(p), Type::This(_) | Type::NoPrefix))
            .and_then(|p| self.u.sym_of(p).or_else(|| self.u.resolve_ref(p)))
            .filter(|&m| self.u.is_module(m))
            .and_then(|m| self.u.module_class(m));
        let mut owner = object.or(self.u.symbol(sym).owner);
        while let Some(o) = owner {
            let s = self.u.symbol(o);
            match s.kind {
                Kind::Package => return !through_class,
                Kind::Class if s.flags.has(OBJECT) => owner = s.owner,
                Kind::Class if local && !projected => (through_class, owner) = (true, s.owner),
                kind => return local && kind.is_term(),
            }
        }
        false
    }

    /// The class or type type reference `part` refers to; `None` for another part or symbol.
    fn named_symbol(&mut self, part: TypeId) -> Option<SymbolId> {
        let sym = match *self.u.ty(part) {
            Type::Sym(_, s) => s,
            Type::TypeRef(p, n) => self.u.resolve(p, n, true)?,
            _ => return None,
        };
        matches!(self.u.symbol(sym).kind, Kind::Class | Kind::Type).then_some(sym)
    }
}
