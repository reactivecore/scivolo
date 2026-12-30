// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Whether two types provably have no value in common (dotty's `provablyDisjoint`).

use super::super::Cmp;
use super::super::refs::Meaning;
use crate::tags::{CASE, ENUM};
use crate::types::{Type, TypeId};
use crate::{ANY, Kind, NOTHING, SymbolId};
use rustc_hash::FxHashSet;

/// How many steps `boundary` takes at most.
const MAX_STEPS: u32 = 64;
/// The annotation class whose subclasses' annotations a disjointness boundary keeps.
const REFINING_ANNOTATION: &str = "scala.annotation.RefiningAnnotation";

pub type Pending = FxHashSet<(TypeId, TypeId)>;

impl Cmp<'_> {
    pub fn provably_disjoint(&mut self, a: TypeId, b: TypeId) -> bool {
        self.disjoint_in(a, b, &mut Pending::default())
    }

    /// Decides whether `a` and `b` provably have no value in common, both widened to class
    /// types, singletons, unions, intersections or type lambdas first (dotty's `provablyDisjoint`):
    /// - `Nothing` is disjoint from everything; a union is disjoint if both sides are, an
    ///   intersection if one side is;
    /// - singletons such as `x.type` or `1` and objects by their value;
    /// - classes when neither derives from the other and one is final (a JDK class as its class
    ///   file says) or an object, or their
    ///   classes (traits left out) are unrelated, or a common base class gets disjoint arguments;
    /// - type lambdas by their arity and result; `AnyKind` is disjoint from nothing.
    ///
    /// `pending` holds the pairs being compared further out, which count as not disjoint.
    pub fn disjoint_in(&mut self, a: TypeId, b: TypeId, pending: &mut Pending) -> bool {
        let (x, y) = (self.boundary(a), self.boundary(b));
        if pending.contains(&(x, y)) {
            return false;
        }
        if x == NOTHING || y == NOTHING || self.is_nothing_class(x) || self.is_nothing_class(y) {
            return true;
        }
        match (*self.u.ty(x), *self.u.ty(y)) {
            (_, Type::Or(p, q, _)) => {
                return self.disjoint_in(x, p, pending) && self.disjoint_in(x, q, pending);
            }
            (_, Type::And(p, q)) => {
                return self.disjoint_in(x, p, pending) || self.disjoint_in(x, q, pending);
            }
            (Type::Or(p, q, _), _) => {
                return self.disjoint_in(p, y, pending) && self.disjoint_in(q, y, pending);
            }
            (Type::And(p, q), _) => {
                return self.disjoint_in(p, y, pending) || self.disjoint_in(q, y, pending);
            }
            _ => {}
        }
        let any_kind = self.u.defn().any_kind;
        if [x, y].iter().any(|&t| self.class_of(t) == Some(any_kind)) {
            return false;
        }
        match (*self.u.ty(x), *self.u.ty(y)) {
            (Type::Lambda { params: p1, result: r1, .. }, Type::Lambda { params: p2, result: r2, .. }) => {
                return self.u.params_of(p1).len() != self.u.params_of(p2).len()
                    || self.disjoint_in(r1, r2, pending);
            }
            (Type::Lambda { .. }, _) | (_, Type::Lambda { .. }) => return true,
            _ => {}
        }
        match (self.unique_value(x), self.unique_value(y)) {
            (Some(Some(s1)), Some(Some(s2))) => return s1 != s2,
            (Some(None), Some(None)) => return x != y,
            (Some(_), Some(_)) => return true,
            (Some(_), None) => return !self.value_derives(x, y),
            (None, Some(_)) => return !self.value_derives(y, x),
            (None, None) => {}
        }
        let (Some(c1), Some(c2)) = (self.class_of(x), self.class_of(y)) else { return false };
        self.disjoint_classes(c1, c2) || self.common_base_with_disjoint_args(x, y, (c1, c2), pending)
    }

    /// `t`'s disjointness boundary ⌈t⌉: class types, unique values, unions, intersections and
    /// lambdas as they are, a type parameter with GADT bounds through its GADT upper bound, a type
    /// variable through its declared upper bound, not what the constraint added to it, others
    /// through their supertype; a capture applied, as `f[t]`, through its upper bound applied.
    fn boundary(&mut self, mut t: TypeId) -> TypeId {
        for _ in 0..MAX_STEPS {
            t = match *self.u.ty(t) {
                Type::Sym(..) | Type::TypeRef(..) | Type::TermRef(..) => {
                    if let Some((_, hi)) = self.gadt_bounds(t) {
                        t = hi;
                        continue;
                    }
                    let Some(s) = self.named(t).and_then(|n| n.sym) else { return t };
                    let sym = self.u.symbol(s);
                    let (kind, flags) = (sym.kind, sym.flags);
                    match kind {
                        Kind::Class if s == self.u.defn().singleton => return ANY,
                        Kind::Class if !self.u.type_params(s).is_empty() => {
                            return self.eta_expand(t).unwrap_or(t);
                        }
                        Kind::Class => return t,
                        Kind::Type | Kind::TypeParam => match self.named(t).map(|n| n.meaning) {
                            Some(Meaning::Alias(a)) => self.normal(a),
                            Some(Meaning::Abstract(_, hi)) => self.normal(hi),
                            _ => return ANY,
                        },
                        _ if flags.has(ENUM) && flags.has(CASE) => return t,
                        _ => match self.u.widen_once(t) {
                            Some(w) => self.normal(w),
                            None => return ANY,
                        },
                    }
                }
                Type::Applied(tycon, args) => match self.named(tycon).and_then(|n| n.sym) {
                    Some(s) if self.u.symbol(s).kind == Kind::Class => return self.with_unannotated_args(t),
                    _ => match self.fold_compiletime(t) {
                        Some(folded) => return folded,
                        None => {
                            let args = self.u.types_of(args).to_vec();
                            let tycon = match *self.u.ty(tycon) {
                                Type::Var(v) if self.vars.instance(v).is_none() => self.vars.declared_hi(v),
                                _ => tycon,
                            };
                            match self.applied_super_type(tycon, &args) {
                                Some(sup) => self.normal(sup),
                                None => return ANY,
                            }
                        }
                    },
                },
                Type::And(..) | Type::Or(..) | Type::Constant(..) | Type::Str(_) | Type::Lambda { .. } => {
                    return t;
                }
                Type::Var(v) => match self.vars.instance(v) {
                    Some(i) => i,
                    None => {
                        let hi = self.vars.declared_hi(v);
                        self.normal(hi)
                    }
                },
                Type::This(_) | Type::Skolem(..) | Type::Super(..) => match self.u.widen_once(t) {
                    Some(w) => self.normal(w),
                    None => return ANY,
                },
                Type::Annotated(p, _) | Type::Refined(p, ..) | Type::Rec(_, p) | Type::ByName(p) => p,
                Type::Match { bound, .. } => self.normal(bound),
                Type::Bounds(_, hi) => hi,
                Type::Wildcard(Some(b)) => b,
                _ => return ANY,
            };
        }
        ANY
    }

    /// Applied class type `t` with the annotations around its arguments dropped, but those of a
    /// `RefiningAnnotation` (dotty's `stripAnnots` in `disjointnessBoundary`), as
    /// `@uncheckedVariance` in a base type of `Iterable[?]`.
    fn with_unannotated_args(&mut self, t: TypeId) -> TypeId {
        let Some((tycon, args)) = self.u.applied(t).map(|(c, a)| (c, a.to_vec())) else { return t };
        let stripped: Vec<TypeId> = args.iter().map(|&a| self.strip_annotations(a)).collect();
        if stripped == args {
            return t;
        }
        let list = self.u.intern_types(&stripped);
        self.u.intern_type(Type::Applied(tycon, list))
    }

    /// `t` without its outer annotations but those of a `RefiningAnnotation`.
    fn strip_annotations(&mut self, t: TypeId) -> TypeId {
        let Type::Annotated(inner, annot) = *self.u.ty(t) else { return t };
        let stripped = self.strip_annotations(inner);
        let class = self.u.class_symbol(annot);
        let refining = class.is_some_and(|c| {
            self.u.linearization(c).into_iter().any(|b| self.u.has_full_name(b, REFINING_ANNOTATION))
        });
        if refining { self.u.derived_annotated(t, stripped) } else { stripped }
    }

    fn is_nothing_class(&mut self, t: TypeId) -> bool {
        let nothing = self.u.defn().nothing;
        self.u.sym_of(t) == Some(nothing)
            || self.u.type_ref(t).is_some() && self.u.resolve_ref(t) == Some(nothing)
    }

    /// The class of class type `t`.
    fn class_of(&mut self, t: TypeId) -> Option<SymbolId> {
        let tycon = self.u.applied(t).map_or(t, |(tycon, _)| tycon);
        let s = self.named(tycon)?.sym?;
        (self.u.symbol(s).kind == Kind::Class).then_some(s)
    }

    /// For a boundary that is a unique value: `Some(Some(s))` for enum case `s`, `Some(None)`
    /// for a constant.
    fn unique_value(&mut self, t: TypeId) -> Option<Option<SymbolId>> {
        match *self.u.ty(t) {
            Type::Constant(..) | Type::Str(_) => Some(None),
            Type::Sym(..) | Type::TermRef(..) => {
                let s = self.named(t)?.sym?;
                self.u.symbol(s).kind.is_term().then_some(Some(s))
            }
            _ => None,
        }
    }

    /// Whether unique value `v`'s class derives from the class of `t`, true if that is unknown.
    fn value_derives(&mut self, v: TypeId, t: TypeId) -> bool {
        let Some(c) = self.class_of(t) else { return true };
        let w = self.u.widen(v);
        match self.u.class_symbol(w) {
            Some(vc) => self.u.may_derive_from(vc, c),
            None => true,
        }
    }
}
