// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! The type arguments of type applications outside the bounds of their parameters, reported
//! after typing.

use super::{Typer, errors};
use crate::tpd::TNodeId;
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use syntax::diag::Message;
use tasty::{Type, TypeId};

/// A type argument outside the bounds of its parameter.
pub struct Violation {
    /// The argument's position among the type arguments.
    pub index: usize,
    /// The upper bound the argument does not conform to.
    pub upper: Option<TypeId>,
    /// The lower bound that does not conform to the argument.
    pub lower: Option<TypeId>,
}

/// Holds the errors of the type applications with arguments outside their bounds, by their
/// trees, until the check after typing reports them in tree order (dotty's `checkBounds` of a
/// `TypeApply` in `PostTyper`).
#[derive(Default)]
pub struct OutOfBounds {
    pending: FxHashMap<TNodeId, Vec<(Span, Message)>>,
    /// The type applications to inferred type variables: their function and arguments.
    inferred: FxHashMap<TNodeId, (TNodeId, Vec<TypeId>)>,
}

impl Typer<'_> {
    /// Records type application `applied` of function `f` to type variables `vars`, whose
    /// instances the check after typing checks against their bounds.
    pub fn record_inferred_type_args(&mut self, applied: TNodeId, f: TNodeId, vars: Vec<TypeId>) {
        self.out_of_bounds.inferred.insert(applied, (f, vars));
    }

    /// Records the errors of the instances of the type variables of type application `t` outside
    /// their bounds, as `Int` inferred for `A <: Singleton` once a local value `x` of `new Inv(x)`
    /// is avoided (dotty's `checkBounds` of the inferred arguments of a `TypeApply`).
    fn check_inferred_type_args(&mut self, t: TNodeId) {
        let Some((f, vars)) = self.out_of_bounds.inferred.remove(&t) else { return };
        let args: Vec<TypeId> = vars.iter().map(|&v| self.zonk(v)).collect();
        if args.iter().any(|&a| !self.open_vars(a).is_empty()) {
            return;
        }
        let mut outside = Vec::new();
        if self.instantiation(f, &args, false, Some(&mut outside)).is_err() || outside.is_empty() {
            return;
        }
        let spans = vec![self.tpd.span(f); args.len()];
        self.record_out_of_bounds(t, &args, &spans, outside);
    }

    /// Records the errors of `violations` of type application `applied` with arguments `args` at
    /// `spans`.
    pub fn record_out_of_bounds(
        &mut self,
        applied: TNodeId,
        args: &[TypeId],
        spans: &[Span],
        violations: Vec<Violation>,
    ) {
        let mut errors = Vec::new();
        for v in violations {
            let at = spans[v.index].focus();
            let shown = self.u.show_scala2_full(args[v.index]);
            if let Some(hi) = v.upper {
                errors.push((
                    at,
                    errors::does_not_conform_to_bound(&shown, "upper", &self.u.show_scala2_full(hi)),
                ));
            }
            if let Some(lo) = v.lower {
                errors.push((
                    at,
                    errors::does_not_conform_to_bound(&shown, "lower", &self.u.show_scala2_full(lo)),
                ));
            }
        }
        self.out_of_bounds.pending.insert(applied, errors);
    }

    /// Drops `caps.Pure` from upper bound `t` at its top, in an intersection and under a type
    /// lambda; none if nothing is left, as for `C <: Pure` (dotty's `dropPure` in
    /// `boundsViolations`, without capture checking).
    pub fn without_pure(&mut self, t: TypeId) -> Option<TypeId> {
        match *self.u.ty(t) {
            Type::And(a, b) => match (self.without_pure(a), self.without_pure(b)) {
                (Some(a1), Some(b1)) if (a1, b1) == (a, b) => Some(t),
                (Some(a1), Some(b1)) => Some(self.u.intern_type(Type::And(a1, b1))),
                (one, other) => one.or(other),
            },
            Type::Lambda { binder, params, result } => {
                let r = self.without_pure(result)?;
                Some(if r == result {
                    t
                } else {
                    self.u.intern_type(Type::Lambda { binder, params, result: r })
                })
            }
            _ => {
                let d = self.u.dealias(t);
                (!self.u.is_class_named(d, tasty::defn::PURE)).then_some(t)
            }
        }
    }

    /// Reports the errors recorded for type application `t`.
    pub fn report_out_of_bounds(&mut self, t: TNodeId) {
        self.check_inferred_type_args(t);
        for (at, msg) in self.out_of_bounds.pending.remove(&t).unwrap_or_default() {
            self.error_at(at, msg);
        }
    }

    /// Refuses each type application with errors recorded that the check after typing did not
    /// reach.
    pub fn refuse_unreached_out_of_bounds(&mut self) {
        let mut spans: Vec<Span> =
            self.out_of_bounds.pending.drain().flat_map(|(_, e)| e).map(|(at, _)| at).collect();
        spans.sort_by_key(|s| s.start());
        if let Some(&at) = spans.first() {
            self.unsupported_at(at, super::implicits::OUTSIDE_BOUNDS.text);
        }
    }
}
