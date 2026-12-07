// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//! The cast to an expected type a tree conforms to only by GADT bounds (dotty's
//! `insertGadtCast`, `approximateGADT`).

use super::Typer;
use super::gadt::plain_type_ref;
use super::gadt_cases::Gadt;
use super::stability::is_stable_path;
use super::type_ops::TypeOps;
use crate::tpd::{TNodeId, Tree as T};
use tasty::{Type, TypeId, Universe};

pub const GADT_HEALED_VIEW: &str = "implicit conversion of a GADT-approximated qualifier";

/// Tells whether `t` is stable (dotty's `isStable`), `annot` marking a type `@uncheckedStable`.
fn is_stable(u: &mut Universe, t: TypeId, annot: TypeId) -> bool {
    match *u.ty(t) {
        Type::Annotated(p, a) => a == annot || is_stable(u, p, annot),
        Type::And(a, b) => {
            is_stable(u, a, annot) && is_concrete(u, b) || is_stable(u, b, annot) && is_concrete(u, a)
        }
        _ => is_stable_path(u, t),
    }
}

/// Drops the annotations around `t`.
fn unannotated(u: &Universe, mut t: TypeId) -> TypeId {
    while let Some((a, _)) = u.annotated(t) {
        t = a;
    }
    t
}

/// Whether `t`, its match types reduced, is a class type or made of them (`isConcrete` of
/// dotty's `realizability`).
fn is_concrete(u: &mut Universe, t: TypeId) -> bool {
    let t = u.dealias(t);
    let t = u.normalized(t);
    match *u.ty(t) {
        Type::Sym(_, s) => u.is_class(s),
        Type::TypeRef(..) => u.resolve_ref(t).is_some_and(|s| u.is_class(s)),
        Type::Applied(tycon, _) => is_concrete(u, tycon),
        Type::Lambda { result, .. } => is_concrete(u, result),
        Type::And(a, b) | Type::Or(a, b, _) => is_concrete(u, a) && is_concrete(u, b),
        Type::Annotated(a, _) => is_concrete(u, a),
        _ => false,
    }
}

impl Typer<'_> {
    /// Casts `tree` to `pt` with `$asInstanceOf$`; a singleton to itself, its widened type
    /// approximated without the GADT bounds, and `pt` unless that approximation conforms to it.
    pub fn gadt_cast(&mut self, tree: TNodeId, pt: TypeId) -> TNodeId {
        let tpe = self.tpd.tpe(tree);
        if !self.is_singleton_tree(tree) {
            return self.type_cast(tree, pt);
        }
        let underlying = unannotated(self.u, tpe);
        let widened = self.u.widen(underlying);
        let approx = self.gadt.approximate(self.u, widened, 1);
        let conj = self.u.intern_type(Type::And(tpe, approx));
        let conj = match self.conforms_without_gadt(approx, pt) {
            true => conj,
            false => self.u.intern_type(Type::And(conj, pt)),
        };
        let annot = self.u.class_ref("scala.annotation.unchecked.uncheckedStable");
        let target = match is_stable(self.u, tpe, annot) && !is_stable(self.u, conj, annot) {
            true => self.u.intern_type(Type::Annotated(conj, annot)),
            false => conj,
        };
        self.type_cast(tree, target)
    }

    /// Whether the type of `tree`, its annotations dropped, is a singleton.
    fn is_singleton_tree(&mut self, tree: TNodeId) -> bool {
        let tpe = self.tpd.tpe(tree);
        let underlying = unannotated(self.u, tpe);
        self.u.is_singleton(underlying)
    }

    /// Tells whether `a` conforms to `b` without the GADT bounds, constraining type variables.
    fn conforms_without_gadt(&mut self, a: TypeId, b: TypeId) -> bool {
        let ops = &mut TypeOps { u: self.u, constraint: &mut self.constraint };
        self.gadt.conforms_without(ops, a, b)
    }

    /// Casts `tree` to `pt` if it conforms to it only by the bounds of the cases being typed, as
    /// a case body `i: Int` returned for a `T` known to be `Int` (dotty's `gadtAdaptBranch`);
    /// type variables constrained by the comparison without them first. Bounds a match type
    /// reduction needs do not count, as for `e: Elem[T]` reducing to `Int` by them.
    pub fn gadt_adapted(&mut self, tree: TNodeId, pt: TypeId) -> TNodeId {
        let tpe = self.tpd.tpe(tree);
        let by_gadt = |t: &mut Self| {
            !t.conforms_without_gadt(tpe, pt) && !t.u.is_subtype_gadt_unused_in(tpe, pt, &mut t.constraint)
        };
        match self.gadt.narrowing(self.u) && by_gadt(self) && self.conforms(tpe, pt) {
            true => self.gadt_cast(tree, pt),
            false => tree,
        }
    }

    /// Casts case body `body` to `pt` if it conforms to it only by the GADT bounds the case added
    /// after `mark`, as `case f: AsFile => f.output` whose type avoiding `f` is `File` for a `T`
    /// bounded below by `File` (dotty's `ensureConforms` in `typedCase`).
    pub fn case_body_conforming(&mut self, body: TNodeId, pt: TypeId, mark: tasty::Mark) -> TNodeId {
        let Some(changes) = self.u.gadt().changes_since(mark) else { return body };
        let tpe = self.tpd.tpe(body);
        self.u.gadt_mut().rollback(mark);
        let conforms = self.conforms(tpe, pt);
        self.u.gadt_mut().redo(changes);
        match conforms {
            true => body,
            false => self.type_cast(body, pt),
        }
    }

    /// Applies `gadt_adapted` to a block's expression, as dotty adapts it while typing the
    /// block; to a closure as a whole.
    pub fn gadt_adapted_in(&mut self, tree: TNodeId, pt: TypeId) -> TNodeId {
        let T::Block { stats, expr } = *self.tpd.tree(tree) else { return self.gadt_adapted(tree, pt) };
        if matches!(self.tpd.tree(expr), T::Closure { .. }) {
            return self.gadt_adapted(tree, pt);
        }
        match self.gadt_adapted_in(expr, pt) {
            adapted if adapted == expr => self.gadt_adapted(tree, pt),
            _ if self.is_singleton_tree(expr) => {
                let span = self.tpd.span(tree);
                self.unsupported_tree(span, "GADT cast of a singleton as a block's expression")
            }
            adapted => {
                let span = self.tpd.span(tree);
                self.build().block(stats, adapted, span)
            }
        }
    }

    /// Casts qualifier `qual` to its widened type approximated by the GADT bounds if that differs,
    /// so that `b.value` selects on `IntBox` where `b: Box[T]` and `T = Int` (dotty's `tryGadt` in
    /// `typedSelect`).
    pub fn gadt_healed(&mut self, qual: TNodeId) -> Option<TNodeId> {
        if !self.gadt.narrowing(self.u) {
            return None;
        }
        let widened = self.tpd.tpe(qual);
        let widened = self.u.widen(widened);
        let approx = self.gadt.approximate(self.u, widened, 1);
        (approx != widened).then(|| self.type_cast(qual, approx))
    }
}

impl Gadt {
    /// Replaces in `t` each symbol of the GADT constraint by its upper bound where it occurs
    /// covariantly, by its lower bound where contravariantly, not inside the bounds, as `Box[T]`
    /// becomes `Box[Int]` for `T = Int`; a match alias's application as it is (dotty's
    /// `ApproximateGadtAccumulator`).
    fn approximate(&self, u: &mut Universe, t: TypeId, variance: i8) -> TypeId {
        let t = match u.dealias(t) {
            d if u.is_match(d) => return t,
            d => d,
        };
        if let Some(s) = plain_type_ref(u, t)
            && variance != 0
            && u.gadt().contains(s)
        {
            return self.bound(u, s, variance);
        }
        match *u.ty(t) {
            Type::Applied(tycon, args) => {
                let n = u.types_of(args).len();
                let variances = u.tycon_variances(tycon, n);
                let args: Vec<_> = (0..n)
                    .map(|i| {
                        let a = u.types_of(args)[i];
                        self.approximate(u, a, variance * variances[i])
                    })
                    .collect();
                let tycon = match plain_type_ref(u, tycon) {
                    Some(s) if variance != 0 && u.gadt().contains(s) => self.bound(u, s, variance),
                    _ => tycon,
                };
                let applied = u.intern_applied(tycon, &args);
                match u.lambda(tycon) {
                    Some(_) => u.beta_reduced(applied),
                    None => applied,
                }
            }
            Type::And(a, b) => {
                let (a, b) = (self.approximate(u, a, variance), self.approximate(u, b, variance));
                u.intern_type(Type::And(a, b))
            }
            Type::Or(a, b, soft) => {
                let (a, b) = (self.approximate(u, a, variance), self.approximate(u, b, variance));
                u.intern_type(Type::Or(a, b, soft))
            }
            _ => t,
        }
    }
}
