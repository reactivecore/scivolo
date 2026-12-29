//! The type arguments of a class, which stays whatever they become.

use super::map::record;
use super::{Type, TypeId, TypeList};
use crate::Universe;
use crate::symbols::Kind;

impl Universe {
    /// Determines the class and the arguments of `t`, a class applied to arguments, if the class is
    /// referred to by a path as of `is_class_by_path`, as `scala.List[A]`: replacing
    /// type variables and normalizing `t` changes only the arguments.
    pub fn class_args(&self, t: TypeId) -> Option<(TypeId, TypeList)> {
        match *self.ty(t) {
            Type::Applied(class, args) if self.is_class_by_path(class) => Some((class, args)),
            _ => None,
        }
    }

    /// Determines whether `t` refers to a class by a path of symbols and `this` alone, as `scala.List`
    /// or `x.C` of a value `x`, so without type variables or applied types.
    pub fn is_class_by_path(&self, t: TypeId) -> bool {
        let Type::Sym(mut prefix, s) = *self.ty(t) else { return false };
        if self.symbol(s).kind != Kind::Class {
            return false;
        }
        while let Some(p) = prefix {
            prefix = match *self.ty(p) {
                Type::Sym(outer, _) => outer,
                Type::This(class) => Some(class),
                Type::Package(_) => None,
                _ => return false,
            };
        }
        true
    }

    /// Replaces the arguments `args` of `t`, an application of `class`, by what `f` maps them to.
    pub fn map_class_args(
        &mut self,
        t: TypeId,
        (class, args): (TypeId, TypeList),
        f: &mut dyn FnMut(&mut Self, TypeId) -> TypeId,
    ) -> TypeId {
        let mut changed: Option<Vec<_>> = None;
        for i in 0..self.types_of(args).len() {
            let a = self.types_of(args)[i];
            let x = f(self, a);
            record(&mut changed, self.types_of(args), i, x);
        }
        changed.map_or(t, |mapped| self.intern_applied(class, &mapped))
    }
}
