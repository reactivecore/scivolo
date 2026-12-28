// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/MacroAnnotations.scala
//   compiler/src/dotty/tools/dotc/transform/Inlining.scala
//! Macro annotations: each definition of a statement list that an annotation extending
//! `scala.annotation.MacroAnnotation` is on, replaced by the definitions its `transform` returns,
//! and its companion by the one returned (dotty's `MacroAnnotations.expandAnnotations`). The
//! inlining expands a list before its children, so the definitions returned are inlined like the
//! others and not expanded again; annotations apply last first.

use super::macro_definitions::is_definition;
use super::macros::{AnnotationCall, Expanded, MacroError};
use super::{Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::RefusalKind;
use names::nme;
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::OpaqueView;
use tasty::defn::MACRO_ANNOTATION;
use tasty::tags::OBJECT;
use tasty::{SymbolId, Type};

impl Inlining<'_> {
    /// Expands the macro annotations on the definitions among the statements of `t`, a template,
    /// block or package, outside quotes.
    pub fn expand_macro_annotations(&mut self, t: TNodeId) -> Result<(), Unsupported> {
        let stats = match *self.tpd.tree(t) {
            T::Template { body: stats, .. } | T::Block { stats, .. } | T::PackageDef { stats, .. } => stats,
            _ => return Ok(()),
        };
        if self.staging > 0 {
            return Ok(());
        }
        let mut stats = self.tpd.items(stats).to_vec();
        let (mut i, mut changed) = (0, false);
        while let Some(&stat) = stats.get(i) {
            let annotations = self.macro_annotations(stat)?;
            if annotations.is_empty() {
                i += 1;
                continue;
            }
            if self.host.lacks_bodies(self.tpd.span(stat)) {
                return Err((self.tpd.span(stat), super::SUSPENDED).into());
            }
            changed = true;
            let companion = self.companion_class_of(stat);
            let at = companion.and_then(|c| stats.iter().position(|&d| self.is_class_def(d, c)));
            let (defs, new_companion) = self.expand_annotations(stat, &annotations, at.map(|j| stats[j]))?;
            if let (Some(j), Some(c)) = (at, new_companion) {
                stats[j] = c;
            }
            let n = defs.len();
            stats.splice(i..=i, defs);
            i += n;
        }
        if changed {
            let new = self.tpd.list(&stats);
            match &mut self.tpd.get_mut(t).tree {
                T::Template { body: stats, .. } | T::Block { stats, .. } | T::PackageDef { stats, .. } => {
                    *stats = new
                }
                _ => unreachable!("a tree with statements"),
            }
        }
        Ok(())
    }

    /// The definitions that macro annotations `annotations` on definition `def` turn it into,
    /// one after the other, and the companion `companion` turns into if it changed.
    fn expand_annotations(
        &mut self,
        def: TNodeId,
        annotations: &[TNodeId],
        mut companion: Option<TNodeId>,
    ) -> Result<(Vec<TNodeId>, Option<TNodeId>), Unsupported> {
        let span = self.tpd.span(def);
        let sym = self.tpd.sym(def).ok_or((span, "a macro annotation on a definition without a symbol"))?;
        let owner =
            self.u.symbol(sym).owner.ok_or((span, "a macro annotation on a definition without an owner"))?;
        let companion_sym = companion.and_then(|c| self.tpd.sym(c));
        let mut defs = vec![def];
        for &annotation in annotations {
            let at =
                defs.iter().position(|&d| self.tpd.sym(d) == Some(sym)).expect("the annotated definition");
            let call = AnnotationCall { annotation, definition: defs[at], companion, owner, span };
            let fresh = self.u.next_symbol();
            let outer = self.u.set_opaque_view(OpaqueView::of_expansion(owner));
            let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
            let expanded = self.host.expand_annotation(lent, &call);
            self.u.set_opaque_view(outer);
            let Some(expanded) = self.expanded_or_reported(expanded, span)? else {
                return Ok((defs, companion));
            };
            let mut made = Vec::new();
            for tree in self.quoted_trees(&expanded, &[])? {
                self.check_macro_tree(tree, owner, Some(owner))?;
                self.own_right_hand_sides(tree);
                let tree = self.retype(tree, &FxHashMap::default(), owner)?;
                self.enter_made(tree, owner, span)?;
                made.push(tree);
            }
            self.check_made(&made, (defs[at], companion), fresh, span)?;
            if let Some(c) = companion_sym {
                let (mut found, rest): (Vec<_>, Vec<_>) =
                    made.into_iter().partition(|&d| self.tpd.sym(d) == Some(c));
                match found.len() {
                    0 => {}
                    1 => companion = found.pop(),
                    _ => return Err((span, "a macro annotation returning its companion twice").into()),
                }
                made = rest;
            }
            if !made.iter().any(|&d| self.tpd.sym(d) == Some(sym)) {
                return Err((span, "a macro annotation that drops the definition it is on").into());
            }
            defs.splice(at..=at, made);
        }
        Ok((defs, companion))
    }

    /// The expansion of `expanded`, or `None` with its errors reported.
    fn expanded_or_reported(
        &mut self,
        expanded: Result<Expanded, MacroError>,
        span: Span,
    ) -> Result<Option<Expanded>, Unsupported> {
        match expanded {
            Ok(mut expanded) => {
                self.report(std::mem::take(&mut expanded.warnings));
                return Ok(Some(expanded));
            }
            Err(MacroError::Unsupported(r)) if r.kind == RefusalKind::Suspended => {
                return Err((span, super::SUSPENDED).into());
            }
            Err(MacroError::Unsupported(_) | MacroError::Search(..)) => {
                return Err((span, "a macro annotation the frontend refuses").into());
            }
            Err(MacroError::Failed(warnings, msg)) => {
                self.report(warnings);
                self.error(span, msg);
            }
            Err(MacroError::Reported(reports, _)) => self.report(reports),
            Err(MacroError::Aborted(warnings)) => self.aborted(warnings, span),
        }
        Ok(None)
    }

    /// The class of the companion of class definition `def`, if it has one.
    fn companion_class_of(&mut self, def: TNodeId) -> Option<SymbolId> {
        let s = self.tpd.sym(def).filter(|&s| self.u.is_class(s))?;
        match self.u.is_module_class(s) {
            true => self.u.companion_class(s),
            false => self.u.companion_module(s).and_then(|m| self.u.module_class(m)),
        }
    }

    fn is_class_def(&self, d: TNodeId, class: SymbolId) -> bool {
        matches!(self.tpd.tree(d), T::TypeDef { .. }) && self.tpd.sym(d) == Some(class)
    }

    /// The typed macro annotations on definition `def`, last first as dotty keeps them; none on
    /// a module value, whose class carries them (dotty's `hasMacroAnnotation`).
    fn macro_annotations(&mut self, def: TNodeId) -> Result<Vec<TNodeId>, Unsupported> {
        let Some(s) = self.tpd.sym(def).filter(|_| is_definition(self.tpd.tree(def))) else {
            return Ok(Vec::new());
        };
        if self.u.annotations(s).is_empty()
            || self.u.symbol(s).kind.is_term() && self.u.symbol(s).flags.has(OBJECT)
        {
            return Ok(Vec::new());
        }
        let base = self.u.class_ref(MACRO_ANNOTATION);
        let Some(base) = self.u.sym_of(base) else { return Ok(Vec::new()) };
        let mut trees = self.host.annotations(s);
        trees.retain(|&t| self.u.class_symbol(self.tpd.tpe(t)).is_some_and(|c| self.u.derives_from(c, base)));
        let typed: Vec<_> = trees.iter().map(|&t| self.u.class_symbol(self.tpd.tpe(t))).collect();
        let classes = self.u.annotations(s).to_vec();
        let span = self.tpd.span(def);
        for c in classes {
            if self.u.derives_from(c, base) && !typed.contains(&Some(c)) {
                let made = self.new_annotation(c, span);
                trees.push(made.ok_or((
                    span,
                    "a macro annotation with arguments in a quote or a library inline body",
                ))?);
            }
        }
        trees.reverse();
        Ok(trees)
    }

    /// `new c()` at `span`, if class `c` has a constructor without parameters: the annotation
    /// of class `c` without arguments on a definition the typer did not type.
    fn new_annotation(&mut self, c: SymbolId, span: Span) -> Option<TNodeId> {
        let ctors = self.u.decls_named(c, nme::CONSTRUCTOR);
        let ctor = ctors.into_iter().find(|&k| {
            let info = self.u.info(k);
            self.u.method(info).is_some_and(|m| m.params.is_empty())
        })?;
        let tpe = crate::defn::type_ref(self.u, c);
        let tpt = self.tpd.node(T::TypeTree { inferred: false }, span, Some(tpe), None);
        let new = self.tpd.node(T::New { tpt }, span, Some(tpe), None);
        let name = self.term_name(ctor);
        let ctor_tpe = self.u.intern_type(Type::Sym(Some(tpe), ctor));
        let select = self.tpd.node(T::Select { qualifier: new, name }, span, Some(ctor_tpe), Some(ctor));
        let args = self.tpd.list(&[]);
        Some(self.tpd.node(T::Apply { fun: select, args }, span, Some(tpe), None))
    }
}
