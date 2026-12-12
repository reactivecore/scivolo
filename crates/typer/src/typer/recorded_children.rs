// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! The children of sealed source classes as proofs of disjointness and sum mirrors see them
//! (dotty's `children` and `addChild`).

use super::{Refusal, Typer};
use crate::sealed::{self, is_accessible_child};
use crate::symbols::Completion;
use names::nme;
use syntax::ast::{NodeId, Span};
use tasty::SymbolId;
use tasty::tags::{ENUM, SEALED};

impl Typer<'_> {
    /// Records in the universe the children of the sealed classes that statements `stats`, typed
    /// next, define, as dotty's `children` finds them when a match type asks: after completing the
    /// classes among `stats` and in each sealed class's companion object unless `stats` are a
    /// block's, the completed classes of
    /// the file with the sealed class as a parent, objects by their values, an enum's cases, the
    /// sealed class itself for an anonymous or local child. A class completed later is added by
    /// `add_late_child`.
    pub fn record_sealed_children(&mut self, stats: &[NodeId]) {
        let defined: Vec<SymbolId> = stats.iter().filter_map(|s| self.syms.by_tree.get(s).copied()).collect();
        let sealed: Vec<SymbolId> = defined
            .iter()
            .copied()
            .filter(|&c| {
                self.u.is_class(c) && self.u.symbol(c).flags.has(SEALED) && !self.u.knows_children(c)
            })
            .collect();
        if sealed.is_empty() {
            return;
        }

        let in_block = self.u.symbol(sealed[0]).owner.is_some_and(|o| self.u.symbol(o).kind.is_term());
        if !in_block {
            for &c in &defined {
                if self.u.is_class(c) {
                    self.complete(c);
                }
            }
            for &s in &sealed {
                self.complete_companion_classes(s);
            }
        }

        for s in sealed {
            let children = self.completed_children(s);
            self.u.set_source_children(s, children);
        }
    }

    /// Lists the children of sealed class `s` as a sum mirror and a macro's `Symbol.children` see
    /// them (dotty's `children`): for a class defined in source, the recorded ones in
    /// the order of their definitions, recorded first as `record_sealed_children` does if its
    /// statements are not typed yet, after completing the classes beside it and in its companion;
    /// marks them queried, so that a child found later is dotty's error. Else `sealed_children`.
    pub fn mirror_children(&mut self, s: SymbolId) -> Result<Vec<SymbolId>, Refusal> {
        if !self.syms.def_trees.contains_key(&s) || self.u.symbol(s).flags.has(ENUM) {
            return self.sealed_children(s);
        }
        if !self.u.knows_children(s) {
            self.complete_sibling_classes(s);
            self.complete_companion_classes(s);
            let children = self.completed_children(s);
            self.u.set_source_children(s, children);
        }

        let Some(children) = self.u.queried_children(s) else { return self.sealed_children(s) };
        let mut keyed: Vec<(u32, SymbolId)> = children
            .into_iter()
            .map(|c| {
                let class = match self.u.is_class(c) {
                    true => c,
                    false => self.u.module_class(c).unwrap_or(c),
                };
                (self.syms.def_trees.get(&class).map_or(0, |&n| self.ast.span(n).start()), c)
            })
            .collect();
        keyed.sort_by_key(|&(start, _)| start);
        Ok(keyed.into_iter().map(|(_, c)| c).collect())
    }

    /// Completes the classes defined in source with the owner of class `s`, in its file.
    fn complete_sibling_classes(&mut self, s: SymbolId) {
        let owner = self.u.symbol(s).owner;
        let file = self.syms.def_trees.get(&s).map(|&n| self.file_of(self.ast.span(n)));
        let defs: Vec<(SymbolId, NodeId)> = self.syms.def_trees.iter().map(|(&k, &v)| (k, v)).collect();
        for (c, node) in defs {
            let same_file = Some(self.file_of(self.ast.span(node))) == file;
            if c != s && same_file && self.u.is_class(c) && self.u.symbol(c).owner == owner {
                self.complete(c);
            }
        }
    }

    /// Completes the companion object of class `s`, if defined in source, and its classes.
    fn complete_companion_classes(&mut self, s: SymbolId) {
        let companion = self.u.companion_module(s).and_then(|m| self.u.module_class(m));
        if let Some(m) = companion.filter(|&m| self.syms.def_trees.contains_key(&m)) {
            self.complete(m);
            let decls = self.u.symbol(m).decls.clone();
            let classes: Vec<SymbolId> = decls.into_iter().filter(|&d| self.u.is_class(d)).collect();
            classes.into_iter().for_each(|d| self.complete(d));
        }
    }

    /// Adds class `cls`, just completed, to the recorded children of its sealed parents, the parent
    /// itself if `cls` is anonymous or local (dotty's `addChild`); reports dotty's error at `tree`
    /// if a proof of disjointness or a sum mirror used them already.
    pub fn add_late_child(&mut self, cls: SymbolId, tree: NodeId) {
        let parents = self.u.parents(cls);
        for p in parents {
            let Some(parent) = self.u.class_symbol(p).filter(|&c| self.u.symbol(c).flags.has(SEALED)) else {
                continue;
            };
            let anonymous = self.u.symbol(cls).name.starts_with(nme::ANON_CLASS);
            if anonymous && self.u.symbol(parent).flags.has(ENUM) {
                continue;
            }
            let child = match is_accessible_child(self.u, cls, parent) {
                true => {
                    self.u.is_module_class(cls).then(|| self.u.source_module(cls)).flatten().unwrap_or(cls)
                }
                false => parent,
            };
            if self.u.add_source_child(parent, child) == Some(true) {
                let (p, c) = (self.syms.described(self.u, parent), self.syms.described(self.u, cls));
                let msg = format!(
                    "children of {p} were already queried before {c} was discovered.\n\
                     As a remedy, you could move {c} on the same nesting level as {p}."
                );
                self.error_at(Span::at(self.ast.span(tree).point()), msg);
            }
        }
    }

    /// The children of sealed class `s` among the completed classes of its file, as
    /// `record_sealed_children` describes them.
    fn completed_children(&mut self, s: SymbolId) -> Vec<SymbolId> {
        if self.u.symbol(s).flags.has(ENUM) {
            return sealed::enum_cases(self.u, s);
        }
        let Some(&def) = self.syms.def_trees.get(&s) else { return vec![s] };
        let file = self.file_of(self.ast.span(def));
        let mut classes: Vec<(u32, SymbolId)> = Vec::new();
        for (&c, &node) in &self.syms.def_trees {
            let span = self.ast.span(node);
            let done = matches!(self.syms.completions.get(&c), Some(Completion::Done));
            if done && self.u.is_class(c) && self.file_of(span) == file {
                classes.push((span.start(), c));
            }
        }

        let mut children = Vec::new();
        for child in sealed::direct_children(self.u, s, &classes) {
            let class = match self.u.is_class(child) {
                true => child,
                false => self.u.module_class(child).unwrap_or(child),
            };
            let child = if is_accessible_child(self.u, class, s) { child } else { s };
            if !children.contains(&child) {
                children.push(child);
            }
        }
        children
    }
}
