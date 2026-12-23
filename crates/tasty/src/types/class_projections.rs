// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Type projections `C#A` of an alias `A` on a class type reduced to the alias (dotty's
//! `reduceProjection`).

use super::{Type, TypeId};
use crate::{Kind, Universe};

impl Universe {
    /// Reduces projection `t`, `C#A` (a reference to a symbol or by name) of type alias `A` on class type `C` (not a path), to the
    /// alias seen from `C`, dealiased (dotty's `reduceProjection` of a class prefix); `None` for
    /// any other type, and for an alias that, seen from `C`, still selects a term of a class type.
    pub fn reduced_class_projection(&mut self, t: TypeId) -> Option<TypeId> {
        let (p, s) = match *self.ty(t) {
            Type::Sym(Some(p), s) => (p, s),
            Type::TypeRef(p, _) => (p, self.resolve_ref(t)?),
            _ => return None,
        };
        if self.symbol(s).kind != Kind::Type || !self.is_class_type(p) {
            return None;
        }
        let alias = self.referenced_alias(t)?;
        (!self.selects_term_of_class_type(alias)).then(|| self.dealias(alias))
    }

    /// Whether type alias member `t` of a class type, as seen from that class type, still selects
    /// a term of it whose type is not a singleton: `this.tail.T` of `C[A, B]#T` becomes
    /// `C[A, B].tail.T`, which dotty approximates by a range over the term's type.
    pub fn selects_term_of_class_type(&mut self, t: TypeId) -> bool {
        self.any_part_mut(t, &mut |u, part| {
            let prefix = match *u.ty(part) {
                Type::Sym(Some(p), s) if u.symbol(s).kind.is_term() => p,
                Type::TermRef(p, _) => p,
                _ => return false,
            };
            u.is_class_type(prefix)
        })
    }

    /// Whether `t` is a class type, or an alias of one, and not a path.
    fn is_class_type(&mut self, t: TypeId) -> bool {
        let t = self.dealias(t);
        match *self.ty(t) {
            Type::Sym(_, c) => self.symbol(c).kind == Kind::Class,
            Type::TypeRef(..) => self.resolve_ref(t).is_some_and(|c| self.symbol(c).kind == Kind::Class),
            Type::Applied(tycon, _) => {
                self.class_symbol(tycon).is_some_and(|c| self.symbol(c).kind == Kind::Class)
            }
            _ => false,
        }
    }

    /// `t` with its projections on class types reduced (`reduced_class_projection`).
    pub fn with_class_projections_reduced(&mut self, t: TypeId) -> TypeId {
        self.map_type(t, &mut |u, part| u.reduced_class_projection(part))
    }
}
