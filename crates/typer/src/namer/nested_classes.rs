//! The classes written in the top-level classes of a run with Java sources.

use crate::symbols::Completion;
use crate::typer::Typer;
use std::sync::Arc;
use syntax::ast::flags::MODULE;
use syntax::ast::{NodeId, Tree};
use tasty::{NestedClass, SymbolId};

impl Typer<'_> {
    /// Records the classes and objects written in the indexed top-level classes `roots` define, if
    /// the run has Java sources: `R` of `object O { class R }`, which a Java source names as `O.R`
    /// before `O` is completed (dotty completes `O` on that name).
    pub fn record_nested_classes(&mut self, roots: &[NodeId]) {
        if self.u.java_sources().is_none_or(|sources| sources.files().is_empty()) {
            return;
        }
        for (class, body) in self.top_level_classes(roots) {
            let nested = self.nested_classes(&body);
            if !nested.is_empty() {
                self.u.record_nested_classes(class, nested);
            }
        }
    }

    /// Completes the Scala classes that classes of the run's Java sources extend, with their base
    /// classes, whose member classes those sources may name.
    pub fn complete_scala_parents_of_java_sources(&mut self) {
        loop {
            let mut pending = self.u.scala_parents_of_java_sources();
            pending.retain(|s| matches!(self.syms.completions.get(s), Some(Completion::Pending { .. })));
            if pending.is_empty() {
                return;
            }
            pending.into_iter().for_each(|s| self.complete_bases(s));
        }
    }

    /// The symbols of the classes `stats` and the packages among them define, with their bodies.
    fn top_level_classes(&self, stats: &[NodeId]) -> Vec<(SymbolId, Vec<NodeId>)> {
        let classes = stats.iter().flat_map(|stat| match *self.ast.tree(*stat) {
            Tree::PackageDef { stats, .. } => self.top_level_classes(self.ast.items(stats)),
            _ => {
                let class = self.syms.by_tree.get(stat).zip(self.class_body(*stat));
                class.map(|(&sym, body)| (sym, body)).into_iter().collect()
            }
        });
        classes.collect()
    }

    fn nested_classes(&self, body: &[NodeId]) -> Arc<[NestedClass]> {
        let nested = body.iter().filter_map(|&stat| {
            let Tree::TypeDef { name, mods, .. } = *self.ast.tree(stat) else { return None };
            let nested = self.nested_classes(&self.class_body(stat)?);
            let object = self.ast.modifiers(mods).flags.is(MODULE);
            let name = self.text(name.name);
            let name = if object { name.strip_suffix('$').unwrap_or(name) } else { name };
            Some(NestedClass { name: name.to_owned(), object, nested })
        });
        nested.collect()
    }

    /// The statements of the class or object class `stat` defines, if it defines one.
    fn class_body(&self, stat: NodeId) -> Option<Vec<NodeId>> {
        let Tree::TypeDef { rhs, .. } = *self.ast.tree(stat) else { return None };
        let Tree::Template { body, .. } = *self.ast.tree(rhs) else { return None };
        Some(self.ast.items(body).to_vec())
    }
}
