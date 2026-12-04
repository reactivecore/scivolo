// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/CrossVersionChecks.scala
//   compiler/src/dotty/tools/dotc/config/Feature.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala

mod marks;

use super::Typer;
use super::top_level_annotations::experimental_import;
use crate::tpd::{self, TNodeId, Tpd, Tree as T, Walk};
use marks::{Mark, in_scope, is_cc_experimental, is_marked, marked_by, message};
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use tasty::{Kind, SymbolId, Type, TypeId};

/// Checks that `@experimental` and `@preview` definitions are used only where they may be: in a
/// definition with the same mark, under `-experimental` or a top-level experimental language
/// import for `@experimental`, under `-preview` for `@preview`; and that an experimental language
/// import that makes code experimental is not local (dotty's `CrossVersionChecks` without its
/// deprecation and `@unroll` checks, and `checkAndAdaptExperimentalImports` for local imports).
#[derive(Default)]
pub struct CrossVersionChecks {
    /// What is checked, in the order of the trees.
    checked: Vec<Checked>,
    /// Whether code owned by a symbol may use the definitions with a mark.
    scopes: FxHashMap<(SymbolId, Mark), bool>,
    /// The source files with a package-level experimental language import that makes code
    /// experimental, where every `@experimental` definition may be used.
    enabling_files: FxHashSet<usize>,
}

/// A tree to check, with its owner.
struct Checked {
    what: What,
    span: Span,
    owner: SymbolId,
}

enum What {
    /// A reference to a definition: an identifier, a selection or an inline call.
    Ref(SymbolId),
    /// `new C`, of this type.
    New(TypeId),
    /// A type tree, of the definitions each part of this type refers to.
    Parts(TypeId),
    /// The annotations of a definition.
    Annotations(SymbolId),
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
    /// Collects the trees under `root` to check and the files with an enabling import; the call
    /// of an inlined call is checked as a reference to the inline method only.
    fn collect(&mut self, t: &mut Typer, root: TNodeId) {
        let mut imports = Vec::new();
        enabling_package_imports(t, root, &mut imports);
        self.enabling_files = imports.into_iter().map(|i| t.file_of(t.tpd.span(i))).collect();
        let mut skipped = FxHashSet::default();
        let checked = &mut self.checked;
        let mut enter = |tpd: &mut Tpd, n: TNodeId, owner: SymbolId| {
            if skipped.contains(&n) {
                return Walk::Skip;
            }
            let (mut span, tpe) = (tpd.span(n), tpd.get(n).tpe);
            let what = match *tpd.tree(n) {
                T::Ident { .. } | T::Select { .. } => tpd.sym(n).map(What::Ref),
                T::New { .. } => tpe.map(What::New),
                T::TypeTree { .. } => tpe.map(What::Parts),
                T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } => tpd.sym(n).map(What::Annotations),
                T::Import { export: false, .. } => Some(What::Import(n)),
                T::Inlined { call: Some(call), .. } => {
                    skipped.insert(call);
                    span = tpd.span(call);
                    tpd.sym(tpd.meth_part(call)).map(What::Ref)
                }
                _ => None,
            };
            checked.extend(what.map(|what| Checked { what, span, owner }));
            Walk::Children
        };
        let owner = t.u.root();
        tpd::traverse(&mut t.tpd, root, owner, &mut enter);
    }

    fn report(mut self, t: &mut Typer) {
        for Checked { what, span, owner } in std::mem::take(&mut self.checked) {
            match what {
                What::Ref(s) => self.check_ref(t, s, span, owner),
                What::New(tpe) => {
                    if let Some(c) = t.u.class_symbol(tpe) {
                        self.check_ref(t, c, span, owner);
                    }
                }
                What::Parts(tpe) => {
                    for s in referenced(t, tpe) {
                        self.check_ref(t, s, span, owner);
                    }
                }
                What::Annotations(s) => self.check_annotations(t, s),
                What::Import(i) => self.check_local_import(t, i, span, owner),
            }
        }
    }

    /// Reports a reference to `s` at `span` in code owned by `owner` if `s` carries a mark that
    /// does not allow it there (dotty's `checkExperimentalRef`, `checkPreviewFeatureRef`).
    fn check_ref(&mut self, t: &mut Typer, s: SymbolId, span: Span, owner: SymbolId) {
        for mark in [Mark::Experimental, Mark::Preview] {
            if !span.exists()
                || !is_marked(t.u, s, mark)
                || self.in_scope(t, owner, mark)
                || self.enabled(t, span, mark)
            {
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
            report_marked(t, marked, mark, span);
        }
    }

    /// Reports each annotation of definition `s` whose class is experimental, unless `s` is in an
    /// experimental scope (dotty's `checkExperimentalAnnots`).
    fn check_annotations(&mut self, t: &mut Typer, s: SymbolId) {
        let annotations = t.syms.annotations.get(&s).cloned().unwrap_or_default();
        for a in annotations {
            let span = t.tpd.span(a);
            let Some(class) = t.tpd.get(a).tpe.and_then(|tpe| t.u.class_symbol(tpe)) else { continue };
            let mark = Mark::Experimental;
            if !span.exists()
                || !is_marked(t.u, class, mark)
                || self.in_scope(t, s, mark)
                || self.enabled(t, span, mark)
            {
                continue;
            }
            if let Some(by) = marked_by(t.u, class, mark) {
                report_marked(t, (class, by), mark, span);
            }
        }
    }

    /// Reports import `i` at `span` in code owned by `owner`, not a package, if it imports an
    /// experimental language feature that makes code experimental outside an experimental scope
    /// (the local imports of dotty's `checkAndAdaptExperimentalImports`).
    fn check_local_import(&mut self, t: &mut Typer, i: TNodeId, span: Span, owner: SymbolId) {
        let T::Import { expr, selectors, .. } = *t.tpd.tree(i) else { return };
        let mark = Mark::Experimental;
        if t.u.symbol(owner).kind == Kind::Package
            || experimental_import(t, expr, selectors).is_none()
            || self.in_scope(t, owner, mark)
            || self.enabled(t, span, mark)
        {
            return;
        }
        t.error_at(span, mark.use_site("feature local import"));
    }

    /// Whether the options of the source file of `span`, or for `@experimental` one of its
    /// package-level imports, allow every definition with `mark` (dotty's `isExperimentalEnabled`,
    /// `isPreviewEnabled`).
    fn enabled(&self, t: &Typer, span: Span, mark: Mark) -> bool {
        let file = t.file_of(span);
        match (t.file_cfgs.get(file), mark) {
            (_, Mark::Experimental) if self.enabling_files.contains(&file) => true,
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

/// Reports a use at `span` of `marked.0`, which carries `mark` by the annotation of `marked.1`,
/// but of an experimental capture checking definition where capture checking is enabled
/// (dotty's `checkExperimentalDef`, `checkPreviewDef`).
fn report_marked(t: &mut Typer, marked: (SymbolId, SymbolId), mark: Mark, span: Span) {
    let (s, by) = marked;
    if mark == Mark::Experimental && cc_enabled(t, span) && is_cc_experimental(t.u, s) {
        return;
    }
    let shown = t.syms.described(t.u, s);
    let text = message(t.u, by, mark);
    let msg = format!("{shown} is marked @{}{text}\n\n{}", mark.shown(), mark.use_site("definition"));
    t.error_at(span, msg);
}

/// Whether the source file of `span` is capture checked.
fn cc_enabled(t: &Typer, span: Span) -> bool {
    let cfg = t.file_cfgs.get(t.file_of(span));
    cfg.map_or(t.features, |c| c.features).capture_checking()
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

/// Adds to `out` each package-level experimental language import under `tree` that makes code
/// experimental (dotty's `isExperimentalEnabledByImport`).
fn enabling_package_imports(t: &Typer, tree: TNodeId, out: &mut Vec<TNodeId>) {
    let T::PackageDef { stats, .. } = *t.tpd.tree(tree) else { return };
    for &s in t.tpd.items(stats) {
        match *t.tpd.tree(s) {
            T::Import { expr, selectors, export: false }
                if experimental_import(t, expr, selectors).is_some() =>
            {
                out.push(s)
            }
            T::PackageDef { .. } => enabling_package_imports(t, s, out),
            _ => {}
        }
    }
}
