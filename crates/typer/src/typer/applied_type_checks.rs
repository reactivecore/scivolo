// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//! The checks of the applied type trees of a typed unit outside patterns (dotty's
//! `checkAppliedType` as `PostTyper` runs it).

use super::Typer;
use super::application_checks::Application;
use super::inferred_type_checks::is_inferred;
use crate::tpd::{self, TNodeId, Tpd, Tree as T, Walk};
use rustc_hash::FxHashSet;
use std::cell::{Cell, RefCell};
use std::ops::ControlFlow;
use syntax::ast::Span;
use tasty::defn::RUNTIME_EXPR;
use tasty::tags::SYNTHETIC;
use tasty::{Mark, SymbolId, TypeId, Universe};

/// The names of the staging methods of `scala.quoted.runtime.Expr` that change the level.
const QUOTE: &str = "quote";
const SPLICE: &str = "splice";
const NESTED_SPLICE: &str = "nestedSplice";

/// A step of the walk over the applied type trees of a unit.
enum Step {
    /// Entering the case with this pattern.
    Case(TNodeId),
    /// Leaving the case entered last.
    End,
    Applied(TNodeId),
    /// A type application, its owner and, outside quotes, the outermost inline call around it in
    /// the unit's sources (`Span::NONE` if none).
    TypeApply(TNodeId, SymbolId, Option<Span>),
    /// A type application of an extractor, as `X.unapply[A]` in `case X(u)`.
    Extractor(TNodeId),
    /// An inferred type tree of a definition or a type argument.
    Inferred(TNodeId),
}

impl Typer<'_> {
    /// Reports each applied type tree outside patterns in unit `root` with an argument outside the
    /// bounds of its parameter, as `V[Int]` for `type V[A <: AnyRef]` (E057), and each applying
    /// an abstract higher-kinded type to a wildcard, as `G[?]` for a type parameter `G[_]` (E043)
    /// (dotty's `checkAppliedType`). Inside a `case`, the check holds the GADT bounds its body was
    /// typed with; inside a case this typer did not type, arguments or bounds with abstract
    /// types are not checked, nor an application with a wildcard that is the F-bound of one of
    /// its arguments, as `BS[?, S]` in `S <: BS[?, S]`. Checks the applications inside the inferred
    /// types of definitions and type arguments as well, as `Contra[Nothing]` of `def foo` in
    /// `def foo = { class A; new Contra[A] }` for `class Contra[-T >: Null]`, until an error was
    /// reported (dotty's `checkInferredWellFormed`). Reports the type applications recorded
    /// with arguments outside their bounds in tree order, those of extractors in patterns too,
    /// refusing those not reached.
    pub fn check_applied_types(&mut self, root: TNodeId) {
        let steps = RefCell::new(Vec::new());
        let calls = RefCell::new(Vec::new());
        let quotes = Cell::new(0i32);
        let mut patterns = FxHashSet::default();
        let owner = self.u.root();
        let mut enter = |tpd: &mut Tpd, t: TNodeId, owner| {
            quotes.set(quotes.get() + stage_change(self.u, tpd, t));
            if let T::Inlined { call: Some(_), .. } = *tpd.tree(t) {
                calls.borrow_mut().push(tpd.span(t).without_inlined_call());
            }
            if patterns.contains(&t) {
                return Walk::Skip;
            }
            match *tpd.tree(t) {
                T::CaseDef { pat, .. } => {
                    patterns.insert(pat);
                    steps.borrow_mut().push(Step::Case(pat));
                    let applied = |&p: &TNodeId| matches!(tpd.tree(p), T::TypeApply { .. });
                    let extractors = tpd.subtrees(pat).into_iter().filter(applied).map(Step::Extractor);
                    steps.borrow_mut().extend(extractors);
                }
                T::AppliedTypeTree { .. } => steps.borrow_mut().push(Step::Applied(t)),
                T::TypeApply { args, .. } => {
                    let inferred =
                        tpd.items(args).iter().filter(|&&a| is_inferred(tpd, a)).map(|&a| Step::Inferred(a));
                    steps.borrow_mut().extend(inferred);
                    let own = |s: &&Span| s.exists() && !s.is_in_other_source();
                    let call = calls.borrow().iter().find(own).copied().unwrap_or(Span::NONE);
                    let call = (quotes.get() <= 0).then_some(call);
                    steps.borrow_mut().push(Step::TypeApply(t, owner, call));
                }
                _ => {}
            }
            Walk::Children
        };
        let mut leave = |tpd: &mut Tpd, t: TNodeId, _| {
            quotes.set(quotes.get() - stage_change(self.u, tpd, t));
            match *tpd.tree(t) {
                T::CaseDef { .. } => steps.borrow_mut().push(Step::End),
                T::Inlined { call: Some(_), .. } => drop(calls.borrow_mut().pop()),
                T::ValDef { tpt, .. } | T::DefDef { tpt, .. }
                    if is_inferred(tpd, tpt)
                        && tpd.sym(t).is_some_and(|s| !self.u.symbol(s).flags.has(SYNTHETIC)) =>
                {
                    steps.borrow_mut().push(Step::Inferred(tpt));
                }
                _ => {}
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
                Step::Inferred(tpt) => self.check_inferred_type(tpt, untyped > 0),
                Step::Extractor(t) => self.report_out_of_bounds(t),
                Step::TypeApply(t, owner, call) => {
                    self.report_out_of_bounds(t);
                    if let Some(call) = call {
                        self.check_type_test_call(t, owner, call);
                    }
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
        let arg_spans: Vec<Span> = args.iter().map(|&a| self.tpd.span(a).focus()).collect();
        let tpe = self.tpd.tpe(t);
        let app = Application {
            tpe,
            tycon,
            args: &arg_types,
            arg_spans: &arg_spans,
            span: self.tpd.span(t),
            recs: &[],
        };
        self.check_application(&app, untyped, None);
    }
}

/// How much call `t` changes the quotation level: 1 for a quote, -1 for a splice, else 0.
fn stage_change(u: &Universe, tpd: &Tpd, t: TNodeId) -> i32 {
    let T::Apply { fun, .. } = *tpd.tree(t) else { return 0 };
    let Some(m) = tpd.sym(tpd.meth_part(fun)) else { return 0 };
    let staging = u.symbol(m).owner.is_some_and(|o| u.has_full_name(o, RUNTIME_EXPR));
    match u.symbol(m).name.as_str() {
        QUOTE if staging => 1,
        SPLICE | NESTED_SPLICE if staging => -1,
        _ => 0,
    }
}
