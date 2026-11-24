// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/PrepareInlineable.scala
//! The repeated parameters of inline accessors as dotty's `makeInlineable` gives them: of the
//! accessed method's parameter type `<repeated>[T]`, passed on without `*`.

use super::TreePickler;
use super::names::inline_accessor_name;
use crate::defn::{REPEATED_ANNOT, type_ref};
use crate::special::entered;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::{Kind, SymbolId, TypeId};

/// The repeated parameters of the inline accessors pickled, and the `<repeated>[T]` type of each
/// one's type tree.
#[derive(Default)]
pub struct RepeatedParams {
    params: FxHashSet<SymbolId>,
    tpts: FxHashMap<TNodeId, TypeId>,
}

impl TreePickler<'_> {
    /// Records the repeated parameters of method `method` among `clauses` if it is an inline
    /// accessor: a parameter of type `Seq[T] @Repeated`.
    pub fn note_repeated_accessor_params(&mut self, method: SymbolId, clauses: &[Vec<TNodeId>]) {
        if inline_accessor_name(self.u, method).is_none() {
            return;
        }
        let Some(scala) = self.u.package("scala") else { return };
        let Some(class) = entered(self.u, scala, nme::REPEATED_PARAM_CLASS, Kind::Class) else { return };
        for &p in clauses.iter().flatten() {
            let (T::ValDef { tpt, .. }, Some(sym)) = (self.tpd.tree(p), self.tpd.sym(p)) else { continue };
            let tpt = *tpt;
            let Some((seq, annot)) = self.u.annotated(self.tpd.tpe(tpt)) else { continue };
            if !matches!(self.tpd.tree(tpt), T::TypeTree { .. })
                || !self.u.is_class_named(annot, REPEATED_ANNOT)
            {
                continue;
            }
            let Some((_, &[elem])) = self.u.applied(seq) else { continue };
            let class_ref = type_ref(self.u, class);
            let repeated = self.u.intern_applied(class_ref, &[elem]);
            self.repeated_params.params.insert(sym);
            self.repeated_params.tpts.insert(tpt, repeated);
        }
    }

    /// The `<repeated>[T]` type type tree `tpt` of an inline accessor's parameter is pickled as.
    pub fn repeated_param_type(&self, tpt: TNodeId) -> Option<TypeId> {
        self.repeated_params.tpts.get(&tpt).copied()
    }

    /// The reference `expr` to an inline accessor's repeated parameter that ascription `expr*` passes on.
    pub fn passed_repeated_param(&self, expr: TNodeId) -> Option<TNodeId> {
        let is_ident = matches!(self.tpd.tree(expr), T::Ident { .. });
        (is_ident && self.tpd.sym(expr).is_some_and(|s| self.repeated_params.params.contains(&s)))
            .then_some(expr)
    }
}
