// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! The type arguments of type applications outside the bounds of their parameters, reported
//! after typing.

use super::{Refusal, Typer, errors};
use crate::tpd::{TNodeId, Tree};
use rustc_hash::FxHashMap;
use syntax::ast::{NodeId, Span};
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
    /// Whether the argument has another kind than the parameter, a proper type without `upper`.
    pub wrong_kind: bool,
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
        let errors = self.violation_errors(args, spans, &violations);
        self.out_of_bounds.pending.insert(applied, errors);
    }

    /// Reports type application `id` of `f` to `args` if `f` is a method of another number of type
    /// parameters (`WrongNumberOfTypeArgs`) or of none, as `m[Int](1)` of `def m(x: Int)`.
    pub fn wrong_type_args_of_method(&mut self, id: NodeId, f: TNodeId, args: &[NodeId]) -> Option<TNodeId> {
        let tpe = self.tpd.tpe(f);
        let info = self.method_info(tpe).unwrap_or(tpe);
        let sym = self.tpd.sym(self.tpd.meth_part(f));
        let Some(params) = self.u.poly(info).map(|p| p.params.to_vec()) else {
            let sym = sym.filter(|_| self.u.method(info).is_some_and(|m| !m.implicit))?;
            let shown = self.shown_located(sym);
            return Some(self.error(id, format!("{shown} does not take type parameters")));
        };
        if params.len() == args.len() {
            return None;
        }
        let names: Vec<String> = params.iter().map(|&(n, _)| self.u.name(n).to_owned()).collect();
        let shown = sym.map_or_else(String::new, |s| self.u.symbol(s).name.clone());
        let actual = self.written_type_args(args);
        Some(self.error(id, errors::wrong_number_of_type_args(&shown, &names, &actual)))
    }

    /// Reports after typing the arguments of `args` at `spans` of a type application that
    /// `violations` name, if one has another kind than its parameter, as `f[List]` of
    /// `def f[A]`; whether one has.
    pub fn wrong_kinds(&mut self, args: &[TypeId], spans: &[Span], violations: &[Violation]) -> bool {
        let found = violations.iter().any(|v| v.wrong_kind);
        if found {
            for (at, msg) in self.violation_errors(args, spans, violations) {
                self.post_typer_error(at, msg);
            }
        }
        found
    }

    /// Makes the errors of `violations` of a type application with arguments `args` at `spans`.
    fn violation_errors(
        &mut self,
        args: &[TypeId],
        spans: &[Span],
        violations: &[Violation],
    ) -> Vec<(Span, Message)> {
        let mut errors = Vec::new();
        for v in violations {
            let at = spans[v.index].focus();
            let shown = self.u.show_scala2_full(args[v.index]);
            if v.wrong_kind && v.upper.is_none() {
                errors.push((at, errors::missing_type_parameter_in_type_app(&shown)));
            }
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
        errors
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

    /// Makes the refusal of a method of type `info` applied to `args` outside its bounds: another
    /// one if they mention a type parameter in scope, as `k(p)` of `def k[A >: Sub, B >: A <: P](b: B)`
    /// for a class's `P` and `Q >: Sub <: P`, which relate `Sub` and `P` only in a method body.
    pub fn outside_bounds(&mut self, info: TypeId, args: &[TypeId]) -> Refusal {
        match args.iter().chain([&info]).any(|&t| self.mentions_type_symbol(t)) {
            true => super::implicits::OUTSIDE_GENERIC_BOUNDS,
            false => super::implicits::OUTSIDE_BOUNDS,
        }
    }

    /// Reports the errors recorded for type application `t`, unless its arguments conform now that
    /// all classes are completed.
    pub fn report_out_of_bounds(&mut self, t: TNodeId) {
        self.check_inferred_type_args(t);
        let Some(errors) = self.out_of_bounds.pending.remove(&t) else { return };
        if self.is_within_bounds(t) {
            return;
        }
        for (at, msg) in errors {
            self.error_at(at, msg);
        }
    }

    /// Checks whether the arguments of type application `t` conform to their bounds.
    fn is_within_bounds(&mut self, t: TNodeId) -> bool {
        let Tree::TypeApply { fun, args } = *self.tpd.tree(t) else { return false };
        let args: Vec<TypeId> = self.tpd.items(args).to_vec().into_iter().map(|a| self.tpd.tpe(a)).collect();
        let mut outside = Vec::new();
        self.instantiation(fun, &args, false, Some(&mut outside)).is_ok() && outside.is_empty()
    }

    /// Refuses each type application with errors recorded that the check after typing did not
    /// reach, but for those in files another process compiles, which checks them.
    pub fn refuse_unreached_out_of_bounds(&mut self) {
        let mut spans: Vec<Span> =
            self.out_of_bounds.pending.drain().flat_map(|(_, e)| e).map(|(at, _)| at).collect();
        spans.retain(|&at| at.is_in_other_source() || !self.files.is_left_out(self.file_of(at)));
        spans.sort_by_key(|s| s.start());
        if let Some(&at) = spans.first() {
            self.unsupported_at(at, super::implicits::OUTSIDE_BOUNDS);
        }
    }
}
