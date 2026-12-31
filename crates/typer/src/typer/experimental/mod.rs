// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/CrossVersionChecks.scala
//   compiler/src/dotty/tools/dotc/config/Feature.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala

mod cc_exception;
pub(super) mod deprecation;
mod import_scopes;
mod marks;
mod report;

use super::Typer;
use super::top_level_annotations::experimental_import;
use crate::tpd::{self, TNodeId, Tpd, Tree as T, Walk};
use cc_exception::CcExperimental;
use deprecation::{check_deprecated_overs, check_deprecated_ref, check_parents};
use import_scopes::ImportScopes;
use marks::{Mark, in_scope, is_marked, marked_by};
use report::report_marked;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::ops::ControlFlow;
use syntax::ast::Span;
use tasty::{Kind, SymbolId, Type, TypeId};

/// Checks that `@experimental` and `@preview` definitions are used only where they may be: in a
/// definition with the same mark, under `-experimental` or after an experimental language import
/// for `@experimental`, under `-preview` for `@preview`; and that an experimental language import
/// that makes code experimental is not local (dotty's `CrossVersionChecks` without its
/// deprecation and `@unroll` checks, and `checkAndAdaptExperimentalImports` for local imports).
#[derive(Default)]
pub struct CrossVersionChecks {
    /// What is checked, in the order of the trees.
    checked: Vec<Checked>,
    /// Whether code owned by a symbol may use the definitions with a mark.
    scopes: FxHashMap<(SymbolId, Mark), bool>,
    cc_experimental: CcExperimental,
}

/// A tree to check, with its owner and whether an experimental language import that makes code
/// experimental comes before it.
pub struct Checked {
    what: What,
    span: Span,
    owner: SymbolId,
    after_import: bool,
}

#[derive(Clone, Copy)]
enum What {
    /// A reference to a definition: an identifier, a selection or an inline call.
    Ref(SymbolId),
    /// `new C`, of this type.
    New(TypeId),
    /// A type tree, of the definitions each part of this type refers to, and whether it is
    /// written.
    Parts(TypeId, bool),
    /// A definition: its annotations, and whether it is deprecated and overrides.
    Annotations(SymbolId),
    /// The parents of a class.
    Parents(TNodeId),
    /// An import that may be experimental.
    Import(TNodeId),
}

impl Typer<'_> {
    /// Reports the uses of `@experimental` and `@preview` definitions in typed unit `root` where
    /// they are not allowed, and the experimental language imports in a class or a method that is
    /// not experimental.
    pub fn check_cross_versions(&mut self, root: TNodeId) {
        let mut checks = CrossVersionChecks::default();
        checks.collect(self, root);
        checks.report(self);
    }
}

impl CrossVersionChecks {
    /// Collects the trees under `root` to check; the call of an inlined call is checked as a
    /// reference to the inline method only, a selection after its qualifier.
    fn collect(&mut self, t: &mut Typer, root: TNodeId) {
        let scopes = RefCell::new(ImportScopes::of(t, root));
        let mut skipped = FxHashSet::default();
        let checked = RefCell::new(std::mem::take(&mut self.checked));
        let selections = RefCell::new(Vec::new());
        let mut enter = |tpd: &mut Tpd, n: TNodeId, owner: SymbolId| {
            if skipped.contains(&n) {
                scopes.borrow_mut().enter(tpd, n);
                return Walk::Skip;
            }
            let (mut span, tpe) = (tpd.span(n), tpd.get(n).tpe);
            let mut after_import = scopes.borrow().enabled();
            let what = match *tpd.tree(n) {
                T::Ident { .. } | T::Select { .. } => tpd.sym(n).map(What::Ref),
                T::New { .. } => tpe.map(What::New),
                T::TypeTree { inferred } => tpe.map(|tpe| What::Parts(tpe, !inferred)),
                T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } => tpd.sym(n).map(What::Annotations),
                T::Template { .. } => Some(What::Parents(n)),
                T::Import { export: false, .. } => {
                    after_import = scopes.borrow().enabled_outside();
                    Some(What::Import(n))
                }
                T::Inlined { call: Some(call), .. } => {
                    skipped.insert(call);
                    span = tpd.span(call);
                    tpd.sym(tpd.meth_part(call)).map(What::Ref)
                }
                _ => None,
            };
            let check = what.map(|what| Checked { what, span, owner, after_import });
            match tpd.tree(n) {
                T::Select { .. } => selections.borrow_mut().extend(check.map(|c| (n, c))),
                _ => checked.borrow_mut().extend(check),
            }
            scopes.borrow_mut().enter(tpd, n);
            Walk::Children
        };
        let mut leave = |tpd: &mut Tpd, n: TNodeId, _: SymbolId| {
            scopes.borrow_mut().leave(tpd, n);
            let selection = selections.borrow_mut().pop_if(|(s, _)| *s == n);
            checked.borrow_mut().extend(selection.map(|(_, c)| c));
            ControlFlow::Continue(())
        };
        let owner = t.u.root();
        tpd::traverse_up(&mut t.tpd, root, owner, &mut enter, &mut leave);
        self.checked = checked.into_inner();
    }

    fn report(mut self, t: &mut Typer) {
        for c in std::mem::take(&mut self.checked) {
            match c.what {
                What::Ref(s) => {
                    self.check_ref(t, s, &c);
                    check_deprecated_ref(t, s, &c);
                }
                What::New(tpe) => {
                    if let Some(class) = t.u.class_symbol(tpe) {
                        self.check_ref(t, class, &c);
                        check_deprecated_ref(t, class, &c);
                    }
                }
                What::Parts(tpe, written) => {
                    for s in referenced(t, tpe) {
                        self.check_ref(t, s, &c);
                        if written && c.span.is_source_derived() {
                            check_deprecated_ref(t, s, &c);
                        }
                    }
                }
                What::Annotations(s) => {
                    self.check_annotations(t, s, &c);
                    check_deprecated_overs(t, s, c.span);
                    t.check_inlined_anon_class(s, c.span);
                    t.check_hidden_extension(s, c.span);
                }
                What::Parents(template) => check_parents(t, template, &c),
                What::Import(i) => self.check_local_import(t, i, &c),
            }
        }
    }

    /// Reports a reference to `s` at `at` if `s` carries a mark that does not allow it there
    /// (dotty's `checkExperimentalRef`, `checkPreviewFeatureRef`).
    fn check_ref(&mut self, t: &mut Typer, s: SymbolId, at: &Checked) {
        for mark in [Mark::Experimental, Mark::Preview] {
            if !is_marked(t.u, s, mark) || self.allowed(t, at, at.owner, mark) {
                continue;
            }
            let class = t.u.symbol(s).owner.filter(|&o| t.u.is_class(o));
            let marked = match marked_by(t.u, s, mark) {
                Some(by) => (s, by),
                None => match class.and_then(|c| Some((c, marked_by(t.u, c, mark)?))) {
                    Some(found) => found,
                    None => continue,
                },
            };
            report_marked(t, &mut self.cc_experimental, marked, mark, at.span);
        }
    }

    /// Reports each annotation of definition `s` whose class is experimental, unless `s` is in an
    /// experimental scope (dotty's `checkExperimentalAnnots`).
    fn check_annotations(&mut self, t: &mut Typer, s: SymbolId, at: &Checked) {
        let annotations = t.syms.annotations.get(&s).cloned().unwrap_or_default();
        for a in annotations {
            let span = t.tpd.span(a);
            let Some(class) = t.tpd.get(a).tpe.and_then(|tpe| t.u.class_symbol(tpe)) else { continue };
            let mark = Mark::Experimental;
            let annotation = Checked { span, ..*at };
            check_deprecated_ref(t, class, &annotation);
            if !is_marked(t.u, class, mark) || self.allowed(t, &annotation, s, mark) {
                continue;
            }
            if let Some(by) = marked_by(t.u, class, mark) {
                report_marked(t, &mut self.cc_experimental, (class, by), mark, span);
            }
        }
    }

    /// Reports import `i` at `at`, not in a package, if it imports an experimental language
    /// feature that makes code experimental outside an experimental scope (the local imports of
    /// dotty's `checkAndAdaptExperimentalImports`).
    fn check_local_import(&mut self, t: &mut Typer, i: TNodeId, at: &Checked) {
        let T::Import { expr, selectors, .. } = *t.tpd.tree(i) else { return };
        let mark = Mark::Experimental;
        if t.u.symbol(at.owner).kind == Kind::Package
            || experimental_import(t, expr, selectors).is_none()
            || self.allowed(t, at, at.owner, mark)
        {
            return;
        }
        t.error_at(at.span, mark.use_site("feature local import"));
    }

    /// Whether code at `at` owned by `owner` may use the definitions with `mark`: it is synthetic,
    /// `owner` is in their scope, or the options of its source file or for `@experimental` an
    /// import before it enable them (dotty's `isExperimentalEnabled`, `isPreviewEnabled`).
    fn allowed(&mut self, t: &mut Typer, at: &Checked, owner: SymbolId, mark: Mark) -> bool {
        if !at.span.exists() || self.in_scope(t, owner, mark) {
            return true;
        }
        let cfg = t.files.cfgs.get(t.file_of(at.span));
        match (cfg, mark) {
            (_, Mark::Experimental) if at.after_import => true,
            (Some(cfg), Mark::Experimental) => cfg.experimental.is_some(),
            (Some(cfg), Mark::Preview) => cfg.preview,
            (None, Mark::Experimental) => t.experimental.is_some(),
            (None, Mark::Preview) => false,
        }
    }

    fn in_scope(&mut self, t: &mut Typer, owner: SymbolId, mark: Mark) -> bool {
        if let Some(&known) = self.scopes.get(&(owner, mark)) {
            return known;
        }
        let found = in_scope(t.u, owner, mark);
        self.scopes.insert((owner, mark), found);
        found
    }
}

/// The definitions the parts of `tpe` refer to (dotty's `foreachPart` of `transformTypeTree`).
fn referenced(t: &mut Typer, tpe: TypeId) -> Vec<SymbolId> {
    let parts = t.type_parts(tpe);
    let symbol = |t: &mut Typer, p: TypeId| match *t.u.ty(p) {
        Type::Sym(_, s) => Some(s),
        Type::TypeRef(..) | Type::TermRef(..) => t.u.resolve_ref(p),
        _ => None,
    };
    parts.into_iter().filter_map(|p| symbol(t, p)).collect()
}
