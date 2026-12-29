// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//   compiler/src/dotty/tools/dotc/transform/Erasure.scala
//! The clash checks of methods with context function results, which wait for the typed right-hand
//! sides: these say which context parameters the class files have as the methods' own.

use super::super::Typer;
use super::OverrideChecks;
use super::name_clashes::ErasedMethod;
use crate::tpd::{TNodeId, Tree, context_result_count};
use names::name_kinds;
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::{Kind, SymbolId, TypeId};

/// The pairs of members that one run of the clash checks compares: those of which one is a method
/// with a context function result, as `def a: Int ?=> Int`, or the others.
#[derive(Default)]
pub struct ComparedPairs {
    /// Whether they are those with a context function result, once the unit is typed.
    pub context_results: bool,
    /// Whether the members met have context function results.
    met: FxHashMap<SymbolId, bool>,
    /// Whether the run left out a pair with a context function result.
    pub left_out: bool,
}

impl ComparedPairs {
    /// Makes the pairs of which one has a context function result.
    pub fn of_context_results() -> ComparedPairs {
        ComparedPairs { context_results: true, ..Default::default() }
    }

    /// Determines whether the run compares members `a` and `b`, noting a pair it leaves for the
    /// run after typing.
    pub fn contain(&mut self, t: &mut Typer<'_>, a: SymbolId, b: SymbolId) -> bool {
        let mut has_context_result = |s| *self.met.entry(s).or_insert_with(|| has_context_result(t, s));
        let either = has_context_result(a) || has_context_result(b);
        self.left_out |= either && !self.context_results;
        either == self.context_results
    }

    /// Determines whether methods `a` and `b`, of one run-time name, have one name in their class
    /// files (`class_file_name`).
    pub fn same_name(&self, t: &mut Typer<'_>, a: SymbolId, b: SymbolId) -> bool {
        !self.context_results || t.class_file_name(a) == t.class_file_name(b)
    }

    /// Erases method or value `m` as its class file has it.
    pub fn erasure(&self, t: &mut Typer<'_>, m: SymbolId) -> ErasedMethod {
        match self.context_results {
            true => t.class_file_erasure(m, false),
            false => t.u.erased_method(m),
        }
    }

    /// `erasure` with value classes semi-erased.
    pub fn value_erasure(&self, t: &mut Typer<'_>, m: SymbolId) -> ErasedMethod {
        match self.context_results {
            true => t.class_file_erasure(m, true),
            false => t.u.erased_method_value(m),
        }
    }
}

impl Typer<'_> {
    /// Notes the errors of the clash checks left out for the classes typed so far, those between
    /// methods of which one has a context function result, as `def a(x: Int): Int` of
    /// `class D extends A` with `def a: Int ?=> Int = 7` of `trait A` (E120), `typed` the unit.
    pub fn check_context_result_clashes(&mut self, typed: TNodeId) {
        let mut waiting = std::mem::take(&mut self.waiting_overrides.context_results);
        let mut seen = FxHashSet::default();
        waiting.retain(|checks| seen.insert(checks.cls));
        if waiting.is_empty() {
            return;
        }
        for t in self.tpd.subtrees(typed) {
            if matches!(self.tpd.tree(t), Tree::DefDef { .. })
                && let Some(m) = self.tpd.sym(t)
            {
                let count = context_result_count(&self.tpd, self.u, t);
                self.u.record_context_result_count(m, count);
            }
        }

        for checks in waiting {
            let mut pairs = ComparedPairs::of_context_results();
            checks.name_clash(self, &mut pairs);
            checks.mirror_name_clash(self, &mut pairs);
            let own = self.u.symbol(checks.cls).decls.clone();
            checks.bridge_clashes(self, &own, &mut pairs);
        }
    }

    /// Determines the erased parameter types and result type method `m` has in its class file:
    /// `(Int)Int` for `def m: Int ?=> Int = 7`, `()Function1` for one without right-hand side
    /// (dotty's `TypeErasure.eraseInfo`); of value classes the semi-erased types if `semi`.
    pub fn class_file_erasure(&mut self, m: SymbolId, semi: bool) -> ErasedMethod {
        let info = self.class_file_info(m);
        match (info == self.u.info(m), semi) {
            (true, false) => self.u.erased_method(m),
            (true, true) => self.u.erased_method_value(m),
            (false, false) => self.u.erased_method_type(info),
            (false, true) => self.u.erased_method_value_type(info),
        }
    }

    /// Determines the type of method `m` with the context parameters its class file has as its own.
    pub fn class_file_info(&mut self, m: SymbolId) -> TypeId {
        let info = self.u.info(m);
        let count = self.u.context_result_count(m).unwrap_or(0);
        self.u.integrated_context_results(info, count).unwrap_or(info)
    }

    /// Determines the name method `m` has in its class file: `a$direct` for
    /// `def a: Int throws E = 7` of a trait or overriding a member, whose context parameters are
    /// all erased (dotty's `erasedName`), else its run-time name.
    pub fn class_file_name(&mut self, m: SymbolId) -> String {
        let name = self.u.symbol(m).run_name().to_owned();
        if self.u.context_result_count(m).is_none_or(|n| n == 0) {
            return name;
        }
        let info = self.u.info(m);
        let result = self.u.result_type(info);
        let direct = self.u.context_params_are_erased(result) && self.is_traits_or_overrides(m);
        if direct { name_kinds::direct(&name) } else { name }
    }

    /// Whether method `m` is a trait's or overrides a member.
    fn is_traits_or_overrides(&mut self, m: SymbolId) -> bool {
        let Some(owner) = self.u.symbol(m).owner else { return false };
        if self.u.is_trait(owner) {
            return true;
        }
        let name = self.u.symbol(m).name.clone();
        let site = self.u.this_type(owner);
        let bases = self.u.linearization(owner).into_iter().skip(1);
        let members: Vec<SymbolId> = bases.flat_map(|b| super::overridable(self.u, b, &name)).collect();
        members.into_iter().any(|d| {
            self.complete(d);
            self.same_member(site, m, d)
        })
    }
}

impl OverrideChecks {
    /// Leaves the clash checks of the pairs that `pairs` left out for the run after typing.
    pub fn wait_for_context_results(&self, t: &mut Typer<'_>, pairs: &ComparedPairs) {
        if pairs.left_out {
            t.waiting_overrides.context_results.push(self.clone());
        }
    }
}

/// Whether `s` is a method whose final result type is a context function type, also a match type
/// that reduces to one.
fn has_context_result(t: &mut Typer<'_>, s: SymbolId) -> bool {
    if t.u.symbol(s).kind != Kind::Def {
        return false;
    }
    let info = t.u.info(s);
    let result = t.u.result_type(info);
    t.u.context_function_method(result).is_some()
}
