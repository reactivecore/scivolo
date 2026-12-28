//! The classes written in the top-level classes of a run with Java sources.

use crate::symbols::Completion;
use crate::typer::Typer;
use std::sync::Arc;
use syntax::ast::flags::MODULE;
use syntax::ast::{NodeId, Tree};
use tasty::{NestedClass, SymbolId, Type};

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

    /// Completes the run's classes and objects that the signatures of class `c`'s members and type
    /// parameters select classes from, if a Java source defines `c`, whose object's class `c` may
    /// be: `O` and `O.A` for a result type `O.A.B` (dotty completes them with the member).
    pub fn complete_java_signature_prefixes(&mut self, c: SymbolId) {
        if self.java_signature_prefixes_completed(c) {
            return;
        }
        let class = if self.u.is_module_class(c) { self.u.companion_class(c).unwrap_or(c) } else { c };
        while self.is_java_source(class) {
            let prefixes = self.signature_prefixes(c);
            let completions = &self.syms.completions;
            if prefixes.iter().any(|s| matches!(completions.get(s), Some(Completion::Completing(_)))) {
                return;
            }
            let mut pending = prefixes;
            pending.retain(|s| matches!(completions.get(s), Some(Completion::Pending { .. })));
            if pending.is_empty() {
                break;
            }
            pending.into_iter().for_each(|s| self.complete(s));
        }
        self.syms.java_signatures_completed.insert(c);
    }

    /// Whether `complete_java_signature_prefixes` has nothing left to complete for class `c`.
    pub fn java_signature_prefixes_completed(&self, c: SymbolId) -> bool {
        !self.u.is_from_classfile(c) || self.syms.java_signatures_completed.contains(&c)
    }

    /// The classes, objects' classes among them, that types in the infos of the members and type
    /// parameters of class `c` select from.
    fn signature_prefixes(&mut self, c: SymbolId) -> Vec<SymbolId> {
        let mut prefixes = Vec::new();
        for d in self.u.decls(c).unwrap_or_default() {
            if self.u.is_class(d) {
                continue;
            }
            let info = self.u.info(d);
            self.u.for_each_part(info, &mut |u, mut part| {
                while let Type::TypeRef(p, _) | Type::TermRef(p, _) | Type::Sym(Some(p), _) = *u.ty(part) {
                    prefixes.push(p);
                    part = p;
                }
            });
        }
        let symbols: Vec<SymbolId> = prefixes.into_iter().filter_map(|p| self.u.resolve_ref(p)).collect();
        let classes = symbols.into_iter().filter_map(|s| match self.u.is_class(s) {
            true => Some(s),
            false => self.u.module_class(s),
        });
        classes.collect()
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
