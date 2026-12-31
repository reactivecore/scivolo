// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The projection of a case's pattern to the type the reachability check compares (dotty's
//! `project` and `erase`).

use super::super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::constant::Constant;
use tasty::tags::{CASE, ENUM, EXTENSION, OBJECT};
use tasty::{ANY, NOTHING, Type, TypeId};

/// A case's pattern as far as the check projects it (dotty's `project`).
pub enum Projected {
    /// A typed pattern `x: T`, by its type with type arguments as wildcards, a literal by its
    /// constant type.
    Typed(TypeId),
    /// An extractor pattern.
    Prod(Prod),
    /// A wildcard or variable pattern.
    Wildcard,
    /// The literal pattern `null`, which the check counts but does not check.
    Null,
    /// Another pattern, which the check neither checks nor counts as matching.
    Other,
}

/// An extractor pattern `fun(args)` matching values of type `tpe` (dotty's `Prod`).
pub struct Prod {
    /// The erased type of the values the pattern matches.
    pub tpe: TypeId,
    /// The `unapply` method's reference; none if its prefix is not stable or it is an extension.
    pub fun: Option<TypeId>,
    /// The projections of the argument patterns.
    pub args: Vec<Projected>,
}

impl Typer<'_> {
    /// Projects pattern `pat`: a typed pattern by its type with type arguments as wildcards, a
    /// literal by its constant type, an extractor pattern by its parts, through binds.
    pub fn case_projection(&mut self, pat: TNodeId) -> Projected {
        match *self.tpd.tree(pat) {
            T::Bind { body, .. } => self.case_projection(body),
            T::Ident { name } if self.text(name.name) == nme::WILDCARD => Projected::Wildcard,
            T::Literal { value: Constant::Null } => Projected::Null,
            T::Literal { .. } => Projected::Typed(self.tpd.tpe(pat)),
            T::Typed { expr, .. } if matches!(self.tpd.tree(expr), T::UnApply { .. }) => {
                self.product_projection(expr, pat)
            }
            T::UnApply { .. } => self.product_projection(pat, pat),
            T::Typed { tpt, .. } => {
                let tpe = self.tpd.tpe(tpt);
                let stripped = self.stripped(tpe);
                Projected::Typed(self.erased_pattern_type(stripped, Type::Bounds(NOTHING, ANY)))
            }
            T::Ident { .. } | T::Select { .. } => {
                let tpe = self.tpd.tpe(pat);
                if self.is_term_ref(tpe) { Projected::Typed(tpe) } else { Projected::Other }
            }
            T::Alternative { trees } => self.alternatives_projection(trees),
            _ => Projected::Other,
        }
    }

    /// Projects extractor pattern `unapply`, typed as `pat`, to a product of the erased type of
    /// `pat` and its argument patterns; an `unapplySeq` pattern to `Other`.
    fn product_projection(&mut self, unapply: TNodeId, pat: TNodeId) -> Projected {
        let T::UnApply { fun, patterns, .. } = *self.tpd.tree(unapply) else { return Projected::Other };
        let mut fun = fun;
        while let T::TypeApply { fun: f, .. } | T::Apply { fun: f, .. } = *self.tpd.tree(fun) {
            fun = f;
        }
        let Some(sym) = self.tpd.sym(fun) else { return Projected::Other };
        if self.u.symbol(sym).name != nme::UNAPPLY {
            return Projected::Other;
        }
        let stable = match *self.tpd.tree(fun) {
            T::Select { qualifier, .. } => self.is_stable_reference(qualifier),
            T::Ident { .. } => true,
            _ => false,
        };
        let extension = self.u.symbol(sym).flags.has(EXTENSION);
        let fun = (stable && !extension).then(|| self.tpd.tpe(fun));
        let stripped = self.stripped(self.tpd.tpe(pat));
        let stripped = self.without_singletons(stripped);
        let tpe = self.erased_pattern_type(stripped, Type::Bounds(NOTHING, ANY));
        let args = self.tpd.items(patterns).to_vec().into_iter().map(|a| self.case_projection(a)).collect();
        Projected::Prod(Prod { tpe, fun, args })
    }

    /// Gives the intersection `t` without its singleton types, as `Int` for `x.type & Int`, and the
    /// type of a value for its singleton type, but for an object's or enum case's; another type
    /// unchanged.
    pub fn without_singletons(&mut self, mut t: TypeId) -> TypeId {
        while let Type::And(a, b) = *self.u.ty(t)
            && let Some(other) = [(a, b), (b, a)].into_iter().find(|&(s, _)| self.u.is_singleton(s))
        {
            t = self.dealiased(other.1);
        }
        if !self.is_term_ref(t) || self.is_unique_value_ref(t) {
            return t;
        }
        let widened = self.u.widen(t);
        self.dealiased(widened)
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
    pub fn is_term_ref(&mut self, t: TypeId) -> bool {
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

    /// Pattern type `t` with the type arguments of classes but arrays and `IArray` as `wildcard`,
    /// refinements as their parents and pattern-bound types as their upper bounds (dotty's `erase`
    /// of a typed pattern).
    pub fn erased_pattern_type(&mut self, t: TypeId, wildcard: Type) -> TypeId {
        let ty = *self.u.ty(t);
        match ty {
            Type::Applied(tycon, _) if self.is_pattern_bound_ref(tycon) => ANY,
            Type::Applied(tycon, args) if !self.is_array_or_opaque_array(tycon) => {
                let wild = self.u.intern_type(wildcard);
                let n = self.u.types_of(args).len();
                let args = self.u.intern_types(&vec![wild; n]);
                self.u.intern_type(Type::Applied(tycon, args))
            }
            Type::Or(a, b, soft) => {
                let (a, b) = (self.erased_pattern_type(a, wildcard), self.erased_pattern_type(b, wildcard));
                self.u.intern_type(Type::Or(a, b, soft))
            }
            Type::And(a, b) => {
                let (a, b) = (self.erased_pattern_type(a, wildcard), self.erased_pattern_type(b, wildcard));
                self.u.intern_type(Type::And(a, b))
            }
            Type::Refined(parent, ..) => self.erased_pattern_type(parent, wildcard),
            _ if self.is_pattern_bound_ref(t) => {
                let Some((_, s)) = self.u.sym_ref(t) else { return ANY };
                let info = self.u.info(s);
                let hi = self.u.bounds(info).map_or(ANY, |(_, hi)| hi);
                self.erased_pattern_type(hi, wildcard)
            }
            _ => t,
        }
    }

    /// Whether `tycon` is `Array` or an opaque type whose right-hand side is an `Array`, as
    /// `IArray` (dotty's `translucentSuperType.isRef(defn.ArrayClass)`).
    pub fn is_array_or_opaque_array(&mut self, tycon: TypeId) -> bool {
        if self.is_array(tycon) {
            return true;
        }
        let Some(s) = self.referenced(tycon) else { return false };
        if !self.u.symbol(s).flags.has(tasty::tags::OPAQUE) {
            return false;
        }
        self.complete(s);
        let Some(mut body) = self.u.seen_opaque_rhs(tycon) else { return false };
        while let Type::Lambda { result: inner, .. } | Type::Alias(inner) = *self.u.ty(body) {
            body = inner;
        }
        let Type::Applied(array, _) = *self.u.ty(body) else { return false };
        let array = self.referenced(array);
        array.is_some() && array == self.defn.array(self.u).ok()
    }

    /// Whether `t` refers to a type a pattern binds, applied or not.
    pub fn is_pattern_bound_ref(&mut self, t: TypeId) -> bool {
        matches!(self.u.sym_ref(t), Some((None, s)) if self.u.is_pattern_bound(s))
    }
}
