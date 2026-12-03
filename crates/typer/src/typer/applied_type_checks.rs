// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//! The checks of the applied type trees of a typed unit outside patterns (dotty's
//! `checkAppliedType` as `PostTyper` runs it).

use super::{Typer, errors};
use crate::tpd::{self, TNodeId, Tpd, Tree as T, Walk};
use rustc_hash::FxHashSet;
use std::cell::RefCell;
use std::ops::ControlFlow;
use tasty::{Kind, Mark, SymbolId, Type, TypeId};

/// The full name of the module of the compile-time operations on `Int`.
const COMPILETIME_INT: &str = "scala.compiletime.ops.int$";

/// A step of the walk over the applied type trees of a unit.
enum Step {
    /// Entering the case with this pattern.
    Case(TNodeId),
    /// Leaving the case entered last.
    End,
    Applied(TNodeId),
    /// A type application and its owner.
    TypeApply(TNodeId, SymbolId),
}

impl Typer<'_> {
    /// Reports each applied type tree outside patterns in unit `root` with an argument outside the
    /// bounds of its parameter, as `V[Int]` for `type V[A <: AnyRef]` (E057), and each applying
    /// an abstract higher-kinded type to a wildcard, as `G[?]` for a type parameter `G[_]` (E043)
    /// (dotty's `checkAppliedType`). Inside a `case`, the check holds the GADT bounds its body was
    /// typed with; inside a case this typer did not type, arguments or bounds with abstract
    /// types are not checked, nor an application with a wildcard that is the F-bound of one of
    /// its arguments, as `BS[?, S]` in `S <: BS[?, S]`. Reports the type applications recorded
    /// with arguments outside their bounds in tree order, refusing those not reached.
    pub fn check_applied_types(&mut self, root: TNodeId) {
        let steps = RefCell::new(Vec::new());
        let mut patterns = FxHashSet::default();
        let owner = self.u.root();
        let mut enter = |tpd: &mut Tpd, t: TNodeId, owner| {
            if patterns.contains(&t) {
                return Walk::Skip;
            }
            match *tpd.tree(t) {
                T::CaseDef { pat, .. } => {
                    patterns.insert(pat);
                    steps.borrow_mut().push(Step::Case(pat));
                }
                T::AppliedTypeTree { .. } => steps.borrow_mut().push(Step::Applied(t)),
                T::TypeApply { .. } => steps.borrow_mut().push(Step::TypeApply(t, owner)),
                _ => {}
            }
            Walk::Children
        };
        let mut leave = |tpd: &mut Tpd, t: TNodeId, _| {
            if matches!(tpd.tree(t), T::CaseDef { .. }) {
                steps.borrow_mut().push(Step::End);
            }
            ControlFlow::Continue(())
        };
        tpd::traverse_up(&mut self.tpd, root, owner, &mut enter, &mut leave);
        self.check_steps(&steps.into_inner());
    }

    /// Checks the applied type trees of `steps`, each under the GADT bounds of its cases (dotty's
    /// `InferredGadtConstraints` in `PostTyper`).
    fn check_steps(&mut self, steps: &[Step]) {
        let mut open: Vec<(Mark, bool)> = Vec::new();
        let mut untyped = 0u32;
        for step in steps {
            match *step {
                Step::Case(pat) => {
                    let mark = self.u.gadt().mark();
                    let state = self.gadt.typed_cases.get(&pat).cloned();
                    let unknown = state.is_none();
                    if let Some(Some(state)) = state {
                        self.u.gadt_mut().redo(state);
                    }
                    untyped += u32::from(unknown);
                    open.push((mark, unknown));
                }
                Step::End => {
                    let Some((mark, unknown)) = open.pop() else { continue };
                    self.u.gadt_mut().rollback(mark);
                    untyped -= u32::from(unknown);
                }
                Step::Applied(t) => self.check_applied_type(t, untyped > 0),
                Step::TypeApply(t, owner) => {
                    self.report_out_of_bounds(t);
                    self.check_type_test_call(t, owner);
                }
            }
        }
        self.refuse_unreached_out_of_bounds();
    }

    /// Checks applied type tree `t`, inside a case this typer did not type if `untyped`.
    fn check_applied_type(&mut self, t: TNodeId, untyped: bool) {
        let T::AppliedTypeTree { tpt, args } = *self.tpd.tree(t) else { return };
        let tycon = self.tpd.tpe(tpt);
        let args = self.tpd.items(args).to_vec();
        let arg_types: Vec<TypeId> = args.iter().map(|&a| self.tpd.tpe(a)).collect();
        let tpe = self.tpd.tpe(t);
        if matches!(self.u.ty(tpe), Type::Error | Type::And(..) | Type::Or(..))
            || arg_types.iter().any(|&a| matches!(self.u.ty(a), Type::Error | Type::ByName(_)))
        {
            return;
        }
        if self.is_unreducible_wild(tycon, &arg_types) {
            let msg = errors::unreducible_application(&self.u.show_user(tycon));
            self.error_at(self.tpd.span(t), msg);
            return;
        }
        let Some(bounds) = self.param_bounds(tpe, tycon, &arg_types) else { return };
        if arg_types.iter().any(|&a| self.u.bounds(a).is_some()) && self.is_wildcard_f_bound(tpe, &arg_types)
        {
            return;
        }
        for ((&a, &arg), bounds) in args.iter().zip(&arg_types).zip(bounds) {
            let Some((lo, hi)) = self.u.bounds(bounds) else { continue };
            if untyped && (self.has_abstract_part(arg) || self.has_abstract_part(bounds)) {
                continue;
            }
            let pure_free = self.without_pure(hi);
            let (arg_lo, arg_hi) = self.u.bounds(arg).unwrap_or((arg, arg));
            let outer = self.u.set_checks_bounds_or_self_type(true);
            let upper = self.is_nothing_arg(arg_lo)
                || pure_free.is_none_or(|hi| self.types().frozen_conforms(arg_lo, hi));
            let hi = pure_free.unwrap_or(hi);
            let lower = self.types().frozen_conforms(lo, arg_hi);
            self.u.set_checks_bounds_or_self_type(outer);
            let at = self.tpd.span(a).focus();
            let shown = self.u.show_user(arg);
            if !upper {
                let msg = errors::does_not_conform_to_bound(&shown, "upper", &self.u.show_user(hi));
                self.error_at(at, msg);
            }
            if !lower {
                let msg = errors::does_not_conform_to_bound(&shown, "lower", &self.u.show_user(lo));
                self.error_at(at, msg);
            }
        }
    }

    /// Whether `tycon` applied to `args` is an abstract higher-kinded type applied to a wildcard
    /// (dotty's `isUnreducibleWild`), opaque types as `O[?]` included; `scala.compiletime.ops.int.S`
    /// of one argument is left out.
    pub fn is_unreducible_wild(&mut self, tycon: TypeId, args: &[TypeId]) -> bool {
        let Some((_, s)) = self.tycon_symbol(tycon) else { return false };
        if !matches!(self.u.symbol(s).kind, Kind::Type | Kind::TypeParam)
            || args.len() == 1 && self.is_compiletime_succ(s)
            || !args.iter().any(|&a| self.u.bounds(a).is_some())
        {
            return false;
        }
        if self.u.symbol(s).flags.has(tasty::tags::OPAQUE) {
            return true;
        }
        self.complete(s);
        let info = self.u.info(s);
        match self.u.lambda(info).map(|l| l.result) {
            Some(result) => self.u.bounds(result).is_some(),
            None => self.u.bounds(info).is_some_and(|(_, hi)| self.u.lambda(hi).is_some()),
        }
    }

    /// Whether `s` is `scala.compiletime.ops.int.S`.
    fn is_compiletime_succ(&mut self, s: SymbolId) -> bool {
        let Some(owner) = self.u.symbol(s).owner else { return false };
        self.u.symbol(s).name == "S" && self.u.full_name(owner) == COMPILETIME_INT
    }

    /// Whether `t` refers to a type parameter or an abstract type member.
    fn has_abstract_part(&mut self, t: TypeId) -> bool {
        let mut found = false;
        self.u.map_type(t, &mut |u, part| {
            if let Some(s) = u.sym_of(part) {
                found |= match u.symbol(s).kind {
                    Kind::TypeParam => true,
                    Kind::Type => u.alias_of(s).is_none(),
                    _ => false,
                };
            }
            None
        });
        found
    }
}
