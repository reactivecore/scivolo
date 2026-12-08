// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PatternMatcher.scala
//! Sequences of equality tests against distinct `Int`-range or `String` literals emitted as a
//! switch: a match on an `Int`-range type or `String` whose patterns are literals (dotty's
//! `collectSwitchCases`, `emitSwitchMatch`).

use super::Translator;
use super::plan::{Plan, PlanId, Test};
use crate::phases::walk::same;
use names::nme;
use syntax::ast::Span;
use syntax::ast::constant::Constant;
use tasty::defn::PrimitiveClass as P;
use tasty::{Erased, Kind};
use typer::tpd::{MatchKind, TNodeId, Tree};

/// The fewest alternatives, with the default, a switch is emitted for.
const MIN_SWITCH_CASES: usize = 4;

/// A case of a switch: its literals, none for the default, and its plan.
type Case = (Vec<TNodeId>, PlanId);

impl Translator<'_, '_> {
    /// Sequence `p` as a switch on `scrutinee`, if it has enough cases.
    pub fn switch(&mut self, scrutinee: TNodeId, p: PlanId) -> Option<TNodeId> {
        let erased = self.l.u.erase(self.l.tpd.tpe(scrutinee));
        let string = Erased::string();
        if !matches!(erased, Erased::Prim(&P::INT | &P::BYTE | &P::SHORT | &P::CHAR)) && erased != string {
            return None;
        }
        let mut seen = Vec::new();
        let cases = self.switch_cases(scrutinee, p, &mut seen);
        let alternatives: usize = cases.iter().map(|(alts, _)| alts.len()).sum();
        (alternatives + 1 >= MIN_SWITCH_CASES).then(|| self.emit_switch(scrutinee, &erased, cases))
    }

    fn switch_cases(&mut self, scrutinee: TNodeId, p: PlanId, seen: &mut Vec<Constant>) -> Vec<Case> {
        if let Plan::Seq { head, tail } = *self.plan(p) {
            if let Plan::Test { test: Test::Equal(tree), scrutinee: s, on_success, .. } = *self.plan(head)
                && same(self.l.tpd, self.l.u, s, scrutinee)
                && !self.can_fall_through(on_success)
                && self.new_constant(tree, seen)
            {
                let mut out = vec![(vec![tree], on_success)];
                out.extend(self.switch_cases(scrutinee, tail, seen));
                return out;
            }
            if let Some(case) = self.alternatives(scrutinee, head, seen) {
                let mut out = vec![case];
                out.extend(self.switch_cases(scrutinee, tail, seen));
                return out;
            }
        }
        vec![(Vec::new(), p)]
    }

    /// The literals and plan of `l: { l2: { tests returning l2 ... return l }; on_success }`.
    fn alternatives(&mut self, scrutinee: TNodeId, p: PlanId, seen: &mut Vec<Constant>) -> Option<Case> {
        let Plan::Labeled { sym: outer, expr } = *self.plan(p) else { return None };
        let Plan::Seq { head, tail: on_success } = *self.plan(expr) else { return None };
        let Plan::Labeled { sym: inner, expr: mut rest } = *self.plan(head) else { return None };
        if self.can_fall_through(on_success) {
            return None;
        }
        let mut alts = Vec::new();
        loop {
            match *self.plan(rest) {
                Plan::Seq { head, tail } => {
                    let Plan::Test { test: Test::Equal(tree), scrutinee: s, on_success, .. } =
                        *self.plan(head)
                    else {
                        return None;
                    };
                    let returns = matches!(*self.plan(on_success), Plan::Return { label } if label == inner);
                    if !(returns && same(self.l.tpd, self.l.u, s, scrutinee) && self.new_constant(tree, seen))
                    {
                        return None;
                    }
                    alts.push(tree);
                    rest = tail;
                }
                Plan::Return { label } if label == outer => return Some((alts, on_success)),
                _ => return None,
            }
        }
    }

    /// Whether `t` is an `Int`-range or `String` literal whose value is not in `seen`, then added
    /// to it.
    fn new_constant(&self, t: TNodeId, seen: &mut Vec<Constant>) -> bool {
        let Tree::Literal { ref value } = *self.l.tpd.tree(t) else { return false };
        let value = match (int_range(value), value) {
            (Some(i), _) => Constant::Int(i),
            (None, Constant::String(_)) => value.clone(),
            _ => return false,
        };
        if seen.contains(&value) {
            return false;
        }
        seen.push(value);
        true
    }

    /// `scrutinee match { case lit | ... => ...; case _ => ... }` on an `Int` or `String`, of the
    /// least upper bound of its cases' types.
    fn emit_switch(&mut self, scrutinee: TNodeId, erased: &Erased, cases: Vec<Case>) -> TNodeId {
        let selector = match erased {
            Erased::Prim(p) if **p != P::INT => self.int_of(scrutinee),
            _ => scrutinee,
        };
        let scrutinee_tpe = self.l.tpd.tpe(selector);
        let mut defs = Vec::new();
        let mut lub = self.nothing_type();
        for (alts, plan) in cases {
            let pat = match alts.as_slice() {
                [] => self.l.wildcard(scrutinee_tpe),
                &[alt] => self.int_literal(alt),
                alts => {
                    let trees: Vec<TNodeId> = alts.iter().map(|&a| self.int_literal(a)).collect();
                    let trees = self.l.tpd.list(&trees);
                    self.node(Tree::Alternative { trees }, scrutinee_tpe, None)
                }
            };
            let body = self.emit(plan);
            let tpe = self.l.tpd.tpe(body);
            lub = self.l.u.lub(lub, tpe);
            defs.push(self.node(Tree::CaseDef { pat, guard: None, body }, tpe, None));
        }
        let cases = self.l.tpd.list(&defs);
        self.node(Tree::Match { selector: Some(selector), cases, kind: MatchKind::Plain }, lub, None)
    }

    /// `t.toInt`, of a `Char`, `Byte` or `Short`.
    fn int_of(&mut self, t: TNodeId) -> TNodeId {
        let tpe = self.l.u.widen(self.l.tpd.tpe(t));
        let tpe = self.l.u.dealias(tpe);
        let tpe = self.l.u.widen(tpe);
        let tpe = self.l.u.join(tpe).unwrap_or(tpe);
        let class = self.l.u.class_symbol(tpe).expect("a primitive class");
        let decls = self.l.u.decls_named(class, nme::TO_INT);
        let to_int = decls.into_iter().find(|&d| self.l.u.symbol(d).kind == Kind::Def).expect("`toInt`");
        let select = self.l.select(t, to_int, Span::NONE);
        let int = crate::definitions::type_ref(self.l.u, self.defs.int);
        self.l.tpd.get_mut(select).tpe = Some(int);
        self.l.positioned(select)
    }

    /// Literal `t` as an `Int` literal unless `Int` or `String`.
    fn int_literal(&mut self, t: TNodeId) -> TNodeId {
        let Tree::Literal { ref value } = *self.l.tpd.tree(t) else { return t };
        let Some(i) = int_range(value).filter(|_| !matches!(value, Constant::Int(_))) else { return t };
        let span = self.l.tpd.span(t);
        self.l.build().literal(Constant::Int(i), span)
    }
}

/// The value of a `Byte`, `Short`, `Char` or `Int` constant as an `Int` (dotty's `isIntRange`
/// and `intValue`).
fn int_range(c: &Constant) -> Option<i32> {
    match *c {
        Constant::Byte(b) => Some(i32::from(b)),
        Constant::Short(s) => Some(i32::from(s)),
        Constant::Char(c) => Some(i32::from(c)),
        Constant::Int(i) => Some(i),
        _ => None,
    }
}
