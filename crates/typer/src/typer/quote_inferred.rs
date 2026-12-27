// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//! Quotes under capture checking: the inferred type arguments of inline methods annotated
//! `@caps.internal.inferred` (dotty's `PostTyper.markInferred`), as the quote's pickle keeps them.

use super::Typer;
use crate::defn::type_ref;
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::FxHashSet;
use syntax::ast::Tree;
use syntax::config::Config;
use tasty::Type;
use tasty::tags::INLINE;

impl Typer<'_> {
    /// Records which source files write capture syntax, for `has_capture_syntax`, if a file is
    /// capture-checked. Called once the unit's trees are as written, before their bodies are typed.
    pub fn record_capture_syntax(&mut self) {
        let checked = |cfg: &Config| cfg.features.capture_checking();
        if self.features.capture_checking() || self.files.cfgs.iter().any(checked) {
            self.files.capture_syntax = Some(self.files_with_capture_syntax());
        }
    }

    /// Whether the current source file of the unit writes a capture set, an annotation other than
    /// the `@Repeated` of `T*`, a function or a by-name type.
    pub fn has_capture_syntax(&self) -> bool {
        match &self.files.capture_syntax {
            Some(files) => files.contains(&self.files.current),
            None => self.files_with_capture_syntax().contains(&self.files.current),
        }
    }

    /// Determines the source files whose trees have capture syntax; a tree without a span counts
    /// for every file.
    fn files_with_capture_syntax(&self) -> FxHashSet<usize> {
        let mut files = FxHashSet::default();
        self.ast.for_each_tree(self.unit, &mut |n| {
            let found = match *self.ast.tree(n) {
                Tree::CapturesAndResult { .. } | Tree::UseRef { .. } => true,
                Tree::Annotated { annot, .. } => !self.is_repeated_syntax(annot),
                Tree::Function { .. } | Tree::ByNameTypeTree { .. } => self.ast.is_type(n),
                _ => false,
            };
            let span = self.ast.span(n);
            if found && span.exists() {
                files.insert(self.file_of(span));
            } else if found {
                files.extend(0..=self.files.starts.len());
            }
            true
        });
        files
    }

    /// Whether `annot` is `new scala.annotation.internal.Repeated()`, which desugaring writes
    /// for `T*`.
    fn is_repeated_syntax(&self, annot: syntax::ast::NodeId) -> bool {
        let Tree::Apply { fun, .. } = *self.ast.tree(annot) else { return false };
        let Tree::Select { qualifier, .. } = *self.ast.tree(fun) else { return false };
        let Tree::New { tpt } = *self.ast.tree(qualifier) else { return false };
        matches!(*self.ast.tree(tpt), Tree::TypedSplice { sym }
            if sym.is_type && self.text(sym.name) == crate::defn::REPEATED_ANNOT)
    }

    /// Whether a term under quote body `body` outside its splices refers to a member whose type
    /// has a capture-checking annotation, which the types drop.
    pub fn refers_to_capturing(&mut self, body: TNodeId) -> bool {
        let mut todo = vec![body];
        while let Some(t) = todo.pop() {
            if !self.is_splice(t) {
                todo.extend(self.tpd.children(t));
            }
            let Some(s) = self.tpd.sym(t).filter(|&s| self.u.symbol(s).kind.is_term()) else { continue };
            let info = self.u.info(s);
            let found = self.u.any_part_mut(info, &mut |u, x| {
                let Some((_, a)) = u.annotated(x) else { return false };
                u.class_symbol(a).is_some_and(|c| u.full_name(c).starts_with("scala.annotation.retains"))
            });
            if found {
                return true;
            }
        }
        false
    }

    /// Marks the inferred type arguments of inline methods under `body`.
    pub fn mark_inferred(&mut self, body: TNodeId) {
        let Some(inferred) = self.resolve_full_name("scala.caps.internal$.inferred", true) else { return };
        let inferred = type_ref(self.u, inferred);
        let mut todo = vec![body];
        while let Some(t) = todo.pop() {
            todo.extend(self.tpd.children(t));
            let T::TypeApply { fun, args } = *self.tpd.tree(t) else { continue };
            if !self.tpd.sym(fun).is_some_and(|f| self.u.symbol(f).flags.has(INLINE)) {
                continue;
            }
            for arg in self.tpd.items(args).to_vec() {
                let arg = match *self.tpd.tree(arg) {
                    T::NamedArg { arg, .. } => arg,
                    _ => arg,
                };
                if let T::TypeTree { inferred: true } = self.tpd.tree(arg)
                    && let Some(tpe) = self.tpd.get(arg).tpe
                {
                    let marked = self.u.intern_type(Type::Annotated(tpe, inferred));
                    let node = self.tpd.get_mut(arg);
                    node.tree = T::TypeTree { inferred: false };
                    node.tpe = Some(marked);
                }
            }
        }
    }
}
