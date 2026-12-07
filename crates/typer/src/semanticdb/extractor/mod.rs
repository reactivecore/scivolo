// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ExtractSemanticDB.scala
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala
//   compiler/src/dotty/tools/dotc/ast/Trees.scala

//! The occurrences of the definitions in a typed source file (dotty's `ExtractSemanticDB.Extractor`
//! without uses, symbol informations and synthetics).

mod excluded;
mod in_source;
mod named_defs;

use super::SymbolNames;
use super::occurrences::{DEFINITION, Occurrences, Range, SymbolOccurrence};
use crate::Typer;
use crate::tpd::{List, TNodeId, Tpd, Tree};
use excluded::excluded_def;
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use syntax::source::{Offset, SourceFile};
use tasty::tags::{ENUM, INVISIBLE};
use tasty::{Kind, Universe};

/// Extracts the occurrences of the definitions in each of the typed source files `files`, their
/// top-level trees, in dotty's traversal order: a definition after the trees inside it, a package
/// clause after its statements, a primary constructor after the class body.
pub fn extract(typer: &mut Typer, files: &[TNodeId]) -> Vec<Occurrences> {
    let mut out = Vec::new();
    for &file in files {
        let index = typer.file_of(typer.tpd.span(file));
        let Some((source, base)) = typer.files.sources.get(index) else { continue };
        let mut extractor = Extractor {
            u: &mut *typer.u,
            tpd: &typer.tpd,
            source,
            base: *base,
            symbols: SymbolNames::new(typer.syms.selves.values().copied()),
            occurrences: Vec::new(),
            generated: FxHashSet::default(),
            selves: FxHashSet::default(),
        };
        extractor.traverse(file);
        out.push(Occurrences { file: source.name.clone(), items: extractor.occurrences });
    }
    out
}

/// The extraction of one source file's occurrences.
struct Extractor<'a> {
    u: &'a mut Universe,
    tpd: &'a Tpd,
    source: &'a SourceFile,
    /// The offset the source file starts at among the unit's sources.
    base: Offset,
    symbols: SymbolNames,
    occurrences: Vec<SymbolOccurrence>,
    /// The occurrences found so far, each kept once.
    generated: FxHashSet<SymbolOccurrence>,
    /// The self definitions of the templates traversed.
    selves: FxHashSet<TNodeId>,
}

impl Extractor<'_> {
    /// Finds the definitions in `t` (dotty's `traverse`).
    fn traverse(&mut self, t: TNodeId) {
        let tpd = self.tpd;
        match *tpd.tree(t) {
            Tree::PackageDef { pid, stats } => {
                self.traverse_list(stats);
                self.package_definition(pid);
            }
            Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. } | Tree::Bind { .. } => {
                self.named_def(t)
            }
            Tree::Template { .. } => self.template(t),
            Tree::Inlined { call, .. } => call.into_iter().for_each(|c| self.traverse(c)),
            Tree::Select { qualifier, .. } if has_length(tpd.span(qualifier)) => self.traverse(qualifier),
            Tree::Select { .. } | Tree::Import { .. } => {}
            Tree::Block { stats, expr } if self.is_probably_lifted(stats) => {
                tpd.items(stats).iter().for_each(|&s| self.traverse_children(s));
                self.traverse(expr);
            }
            _ => self.traverse_children(t),
        }
    }

    fn traverse_children(&mut self, t: TNodeId) {
        self.tpd.children(t).into_iter().for_each(|c| self.traverse(c));
    }

    fn traverse_list(&mut self, l: List) {
        self.tpd.items(l).iter().for_each(|&c| self.traverse(c));
    }

    /// Defines the package of package clause `pid` unless it is the empty or the root package.
    fn package_definition(&mut self, pid: TNodeId) {
        let span = self.tpd.span(pid);
        let Some(sym) = self.tpd.sym(pid).filter(|_| has_length(span)) else { return };
        let at = match *self.tpd.tree(pid) {
            Tree::Select { qualifier, .. } => select_span(span, self.tpd.span(qualifier)),
            _ => span,
        };
        self.register_definition(sym, at, None);
    }

    /// Finds the definitions of template `t` of a class: its parents, self, body and primary
    /// constructor; none in the class of a `@main` method.
    fn template(&mut self, t: TNodeId) {
        let tpd = self.tpd;
        let (Tree::Template { constr, parents, self_, body }, Some(sym)) = (tpd.tree(t), tpd.sym(t)) else {
            return;
        };
        let (constr, parents, self_, body) = (*constr, *parents, *self_, *body);
        let class = if self.u.symbol(sym).kind == Kind::Class { Some(sym) } else { self.u.symbol(sym).owner };
        let flags = class.map(|c| self.u.symbol(c).flags).unwrap_or_default();
        if flags.has(INVISIBLE) {
            return;
        }
        tpd.items(parents).iter().filter(|&&p| has_length(tpd.span(p))).for_each(|&p| self.traverse(p));
        if let Some(s) = self_.filter(|&s| has_length(tpd.span(s))) {
            self.selves.insert(s);
            self.traverse(s);
        }
        let stats = tpd.items(body);
        let first_import = stats.iter().position(|&s| matches!(tpd.tree(s), Tree::Import { .. }));
        let skipped = first_import.filter(|_| flags.has(ENUM));
        stats.iter().enumerate().filter(|&(i, _)| Some(i) != skipped).for_each(|(_, &s)| self.traverse(s));
        let Some(ctor) = tpd.sym(constr).filter(|&c| !excluded_def(self.u, c)) else { return };
        self.constructor_params(constr);
        let at = self.name_span(constr, ctor);
        self.register_definition(ctor, Span::new(at.start(), at.start(), at.start()), Some(true));
    }

    /// Records an occurrence of `symbol` defined at `span` unless recorded before.
    fn occurrence(&mut self, span: Span, symbol: String) {
        if !span.exists() || span.is_in_other_source() || symbol.is_empty() {
            return;
        }
        let range = Range::of(span, self.source, self.base);
        let occurrence = SymbolOccurrence { range, symbol, role: DEFINITION };
        if self.generated.insert(occurrence.clone()) {
            self.occurrences.push(occurrence);
        }
    }
}

/// Determines whether `span` exists and is not empty (dotty's `hasLength`).
fn has_length(span: Span) -> bool {
    span.exists() && span.start() != span.end()
}

/// The span of the name of a selection of span `span` from a qualifier of span `qualifier`
/// (dotty's `selectSpan`).
fn select_span(span: Span, qualifier: Span) -> Span {
    match qualifier.end() < span.end() {
        true => Span::new(span.point(), span.end(), span.point()),
        false => Span::new(qualifier.end(), span.end(), qualifier.end()),
    }
}
