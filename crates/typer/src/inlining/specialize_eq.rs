// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//! `==` and `!=` on generic values that inlining makes primitive.

use super::Inlining;
use crate::tpd::{TNodeId, Tree as T};
use tasty::{MAX_STEPS, SymbolId, Type, TypeId};

impl Inlining<'_> {
    /// Makes retyped call `t` of `Any`'s `==` or `!=` on two values of the same primitive class one
    /// of that class's method, as `a == b` of `inline def same[A](a: A, b: A) = a == b` inlined with
    /// `A = Double`, false for `NaN` (dotty's `specializeEq`).
    pub fn specialize_eq(&mut self, t: TNodeId) {
        let T::Apply { fun, args } = *self.tpd.tree(t) else { return };
        let T::Select { qualifier, name } = *self.tpd.tree(fun) else { return };
        let &[arg] = self.tpd.items(args) else { return };
        let any = self.u.defn().any;
        let equality = [names::nme::EQ, names::nme::NE].contains(&self.names.text(name.name));
        if !equality || self.tpd.sym(fun).is_none_or(|s| self.u.symbol(s).owner != Some(any)) {
            return;
        }

        let (left, right) = (self.tpd.tpe(qualifier), self.tpd.tpe(arg));
        let Some(class) = self.primitive_class(left, MAX_STEPS) else { return };
        if self.primitive_class(right, MAX_STEPS) != Some(class) {
            return;
        }
        let methods = self.u.decls_named(class, self.names.text(name.name));
        let method = methods.into_iter().find(|&m| {
            let info = self.u.info(m);
            let param = self.u.method(info).and_then(|mt| mt.params.first().map(|&(_, p)| p));
            param.is_some_and(|p| self.u.class_symbol(p) == Some(class))
        });

        if let Some(m) = method {
            let tpe = self.u.intern_type(Type::Sym(Some(left), m));
            let node = self.tpd.get_mut(fun);
            (node.sym, node.tpe) = (Some(m), Some(tpe));
        }
    }

    /// Finds the primitive value class other than `Unit` that `t` derives from: through opaque types
    /// and upper bounds, by either side of an intersection, as `Double` for `Dbl.T & Double`, by both
    /// sides of a union, or by the other one of `Nothing` (dotty's `derivesFrom`).
    fn primitive_class(&mut self, t: TypeId, steps: u32) -> Option<SymbolId> {
        let steps = steps.checked_sub(1)?;
        let widened = self.u.widen(t);
        let t = self.u.dealias(widened);
        match *self.u.ty(t) {
            Type::And(a, b) => self.primitive_class(a, steps).or_else(|| self.primitive_class(b, steps)),
            Type::Or(a, b, _) => {
                let nothing = Some(self.u.defn().nothing);
                if self.u.class_symbol(a) == nothing {
                    return self.primitive_class(b, steps);
                }
                let class = self.primitive_class(a, steps)?;
                let same = self.u.class_symbol(b) == nothing || self.primitive_class(b, steps) == Some(class);
                same.then_some(class)
            }
            Type::Refined(parent, ..) | Type::Rec(_, parent) => self.primitive_class(parent, steps),
            _ => match self.u.referenced(t) {
                Some(s) if self.u.is_class(s) => self.u.primitive_class(s).map(|_| s),
                _ => {
                    let seen = self.u.seen_opaque_rhs(t).or_else(|| self.u.abstract_upper(t))?;
                    self.primitive_class(seen, steps)
                }
            },
        }
    }
}
