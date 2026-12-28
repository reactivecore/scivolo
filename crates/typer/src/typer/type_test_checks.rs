// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PatternMatcher.scala
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala
//! The type tests erasure checks, once the inline calls are expanded.

use super::irrefutable::check::extractor_arg_types;
use super::testable_types::in_unit;
use super::{Pt, Typer};
use crate::tpd::{TNodeId, Tpd, Tree as T};
use syntax::ast::Span;
use tasty::defn::RUNTIME_EXPR;
use tasty::tags::INLINE;
use tasty::{TypeId, Universe};

/// The names of the staging methods of `scala.quoted.runtime.Expr` that change the level.
const QUOTE: &str = "quote";
const SPLICE: &str = "splice";
const NESTED_SPLICE: &str = "nestedSplice";

impl Typer<'_> {
    /// Reports the type tests of `root`, whose inline calls are expanded, outside inline
    /// definitions and quotes, as erasure does: `x.isInstanceOf[T]` as `check_type_test_call`, and
    /// a type pattern `case _: T` in the expansion of a call as `warn_unchecked_type_test`, one
    /// outside being checked when it is typed, and none if not `patterns`. A test in code of
    /// another source is reported at the outermost call in the unit.
    pub fn check_type_tests(&mut self, root: TNodeId, patterns: bool) {
        TypeTestChecks { patterns, calls: Vec::new(), quotes: 0 }.visit(self, root);
    }
}

/// The walk over a unit's trees that finds its type tests.
struct TypeTestChecks {
    /// Whether to check the type patterns of expansions.
    patterns: bool,
    /// The spans of the inline calls whose expansions the walk is in, the innermost last.
    calls: Vec<Span>,
    /// The quotation level.
    quotes: i32,
}

impl TypeTestChecks {
    fn visit(&mut self, t: &mut Typer<'_>, tree: TNodeId) {
        match *t.tpd.tree(tree) {
            T::ValDef { .. } | T::DefDef { .. }
                if t.tpd.sym(tree).is_some_and(|s| t.u.symbol(s).flags.has(INLINE)) =>
            {
                return;
            }
            T::Inlined { call, bindings, expansion } => {
                let bindings = t.tpd.items(bindings).to_vec();
                self.outside_call(|w| bindings.into_iter().for_each(|b| w.visit(t, b)));
                if call.is_none() {
                    self.outside_call(|w| w.visit(t, expansion));
                } else {
                    self.calls.push(t.tpd.span(tree).without_inlined_call());
                    self.visit(t, expansion);
                    self.calls.pop();
                }
                return;
            }
            T::TypeApply { .. } if self.quotes <= 0 => t.check_type_test_call(tree, self.call()),
            T::Match { selector: Some(selector), cases, .. }
                if self.patterns && self.quotes <= 0 && !self.calls.is_empty() =>
            {
                let sel = (!t.is_unchecked_selector(selector)).then(|| t.tpd.tpe(selector));
                for case in t.tpd.items(cases).to_vec() {
                    if let T::CaseDef { pat, .. } = *t.tpd.tree(case) {
                        self.visit_pattern(t, pat, sel, None);
                    }
                }
            }
            _ => {}
        }

        let stage = stage_change(t.u, &t.tpd, tree);
        self.quotes += stage;
        for c in t.tpd.children(tree) {
            self.visit(t, c);
        }
        self.quotes -= stage;
    }

    /// Checks the type patterns in `pat`, matched against a value of type `sel`, none if it is not
    /// known or `@unchecked`; `bind` is the outermost bind around `pat` that binds the same value,
    /// where dotty reports a test from.
    fn visit_pattern(&mut self, t: &mut Typer<'_>, pat: TNodeId, sel: Option<TypeId>, bind: Option<TNodeId>) {
        match *t.tpd.tree(pat) {
            T::Bind { body, .. } => self.visit_pattern(t, body, sel, bind.or(Some(pat))),
            T::Alternative { trees } => {
                for alt in t.tpd.items(trees).to_vec() {
                    self.visit_pattern(t, alt, sel, None);
                }
            }
            T::Typed { expr, tpt } => {
                let tpe = t.tpd.tpe(tpt);
                if let Some(sel) = sel {
                    let mut at = t.tpd.span(bind.unwrap_or(pat));
                    if at.exists() && !at.is_in_other_source() {
                        at = Span::new(at.start(), at.end(), at.start());
                    }
                    let trusted = t.is_trusted_extractor(expr);
                    t.warn_unchecked_type_test(Pt::Type(sel), (tpe, trusted), in_unit(at, self.call()));
                }
                self.visit_pattern(t, expr, Some(tpe), None);
            }
            T::UnApply { fun, patterns, .. } => {
                let patterns = t.tpd.items(patterns).to_vec();
                let n = patterns.len();
                let components = sel.and_then(|value| t.component_types(fun, value, n));
                let types = components.or_else(|| extractor_arg_types(t, fun, n));
                let types = types.unwrap_or_default();
                for (i, p) in patterns.into_iter().enumerate() {
                    self.visit_pattern(t, p, types.get(i).copied(), None);
                }
            }
            _ => {}
        }
    }

    /// Runs `f` outside the innermost inline call.
    fn outside_call(&mut self, f: impl FnOnce(&mut Self)) {
        let call = self.calls.pop();
        f(self);
        self.calls.extend(call);
    }

    /// The outermost inline call around the walk in the unit's sources, `Span::NONE` if none.
    fn call(&self) -> Span {
        let own = |s: &&Span| s.exists() && !s.is_in_other_source();
        self.calls.iter().find(own).copied().unwrap_or(Span::NONE)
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
