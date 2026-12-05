// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The projection of a case's pattern to the type the reachability check compares (dotty's
//! `project` and `erase`).

use super::super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::constant::Constant;
use tasty::tags::{CASE, ENUM, OBJECT};
use tasty::{ANY, NOTHING, Type, TypeId};

/// A case's pattern as far as the check projects it (dotty's `project`).
pub enum Projected {
    /// A typed pattern `x: T`, by its type with type arguments as wildcards.
    Typed(TypeId),
    /// A wildcard or variable pattern.
    Wildcard,
    /// The literal pattern `null`, which the check counts but does not check.
    Null,
    /// Another pattern, which the check neither checks nor counts as matching.
    Other,
}

impl Typer<'_> {
    /// Projects pattern `pat`: a typed pattern by its type with type arguments as wildcards,
    /// through binds.
    pub fn case_projection(&mut self, pat: TNodeId) -> Projected {
        match *self.tpd.tree(pat) {
            T::Bind { body, .. } => self.case_projection(body),
            T::Ident { name } if self.text(name.name) == nme::WILDCARD => Projected::Wildcard,
            T::Literal { value: Constant::Null } => Projected::Null,
            T::Typed { expr, tpt } if !matches!(self.tpd.tree(expr), T::UnApply { .. }) => {
                let tpe = self.tpd.tpe(tpt);
                let stripped = self.stripped(tpe);
                Projected::Typed(self.erased_pattern_type(stripped))
            }
            T::Ident { .. } | T::Select { .. } => {
                let tpe = self.tpd.tpe(pat);
                if self.is_term_ref(tpe) { Projected::Typed(tpe) } else { Projected::Other }
            }
            T::Alternative { trees } => self.alternatives_projection(trees),
            _ => Projected::Other,
        }
    }

    /// Projects alternatives `trees` to the union of their types if each is a typed pattern or
    /// names a stable value (dotty's `Or` of their projections), else to `Other`.
    fn alternatives_projection(&mut self, trees: crate::tpd::List) -> Projected {
        let mut union = None;
        for alt in self.tpd.items(trees).to_vec() {
            let Projected::Typed(t) = self.case_projection(alt) else { return Projected::Other };
            union = Some(union.map_or(t, |u| self.u.intern_type(Type::Or(u, t, false))));
        }
        union.map_or(Projected::Other, Projected::Typed)
    }

    /// Whether `t` is the singleton type of a stable identifier pattern, as `K.x` or `E.A`.
    fn is_term_ref(&mut self, t: TypeId) -> bool {
        match *self.u.ty(t) {
            Type::TermRef(..) => true,
            Type::Sym(_, s) => self.u.symbol(s).kind.is_term(),
            _ => false,
        }
    }

    /// Whether `t` refers to an object or an enum case value, which dotty's `toUnderlying` keeps.
    pub fn is_unique_value_ref(&mut self, t: TypeId) -> bool {
        let s = match *self.u.ty(t) {
            Type::Sym(_, s) => s,
            Type::TermRef(p, n) => match self.u.resolve(p, n, false) {
                Some(s) => s,
                None => return false,
            },
            _ => return false,
        };
        let sym = self.u.symbol(s);
        sym.kind.is_term() && (sym.flags.has(OBJECT) || sym.flags.has(ENUM) && sym.flags.has(CASE))
    }

    /// Pattern type `t` with the type arguments of classes but arrays and `IArray` as wildcards,
    /// refinements as their parents and pattern-bound types as their upper bounds (dotty's `erase`
    /// of a typed pattern).
    fn erased_pattern_type(&mut self, t: TypeId) -> TypeId {
        let ty = *self.u.ty(t);
        match ty {
            Type::Applied(tycon, _) if self.is_pattern_bound_ref(tycon) => ANY,
            Type::Applied(tycon, args) if !self.is_array_or_opaque_array(tycon) => {
                let wild = self.u.intern_type(Type::Bounds(NOTHING, ANY));
                let n = self.u.types_of(args).len();
                let args = self.u.intern_types(&vec![wild; n]);
                self.u.intern_type(Type::Applied(tycon, args))
            }
            Type::Or(a, b, soft) => {
                let (a, b) = (self.erased_pattern_type(a), self.erased_pattern_type(b));
                self.u.intern_type(Type::Or(a, b, soft))
            }
            Type::And(a, b) => {
                let (a, b) = (self.erased_pattern_type(a), self.erased_pattern_type(b));
                self.u.intern_type(Type::And(a, b))
            }
            Type::Refined(parent, ..) => self.erased_pattern_type(parent),
            _ if self.is_pattern_bound_ref(t) => {
                let Some((_, s)) = self.u.sym_ref(t) else { return ANY };
                let info = self.u.info(s);
                let hi = self.u.bounds(info).map_or(ANY, |(_, hi)| hi);
                self.erased_pattern_type(hi)
            }
            _ => t,
        }
    }

    /// Whether `tycon` is `Array` or an opaque type whose right-hand side is an `Array`, as
    /// `IArray` (dotty's `translucentSuperType.isRef(defn.ArrayClass)`).
    fn is_array_or_opaque_array(&mut self, tycon: TypeId) -> bool {
        if self.is_array(tycon) {
            return true;
        }
        let Some(s) = self.referenced(tycon) else { return false };
        if !self.u.symbol(s).flags.has(tasty::tags::OPAQUE) {
            return false;
        }
        self.complete(s);
        let mut body = self.u.opaque_alias(s).unwrap_or_else(|| self.u.info(s));
        while let Type::Lambda { result: inner, .. } | Type::Alias(inner) = *self.u.ty(body) {
            body = inner;
        }
        let Type::Applied(array, _) = *self.u.ty(body) else { return false };
        let array = self.referenced(array);
        array.is_some() && array == self.defn.array(self.u).ok()
    }

    /// Whether `t` refers to a type a pattern binds, applied or not.
    fn is_pattern_bound_ref(&mut self, t: TypeId) -> bool {
        matches!(self.u.sym_ref(t), Some((None, s)) if self.u.is_pattern_bound(s))
    }
}
