// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ExtractSemanticDB.scala
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala
//   compiler/src/dotty/tools/dotc/ast/Trees.scala

//! The occurrences, symbol informations and synthetics of a typed source file (dotty's
//! `ExtractSemanticDB.Extractor`).

mod constructors;
mod excluded;
mod imports;
mod in_source;
mod infos;
mod named_defs;
mod pattern_defs;
mod references;
mod synthetics;

use super::SymbolNames;
use super::infos::SymbolKinds;
use super::occurrences::{Occurrences, Range, SymbolOccurrence};
use super::scopes::Scopes;
use crate::Typer;
use crate::tpd::{List, TNodeId, Tpd, Tree};
use excluded::excluded_def;
use in_source::EndMarked;
use infos::Registered;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use syntax::names::Names;
use syntax::source::{Offset, SourceFile};
use tasty::tags::{ENUM, INVISIBLE};
use tasty::{Kind, SymbolId, Universe};

/// Extracts the occurrences of the definitions and references in each of the typed source files
/// `files`, their top-level trees, in dotty's traversal order: a definition after the trees inside
/// it, a package clause after its statements, a primary constructor after the class body.
pub fn extract(typer: &mut Typer, files: &[TNodeId]) -> Vec<Occurrences> {
    let mut out = Vec::new();
    let end_marked = EndMarked::of(typer);
    for &file in files {
        let index = typer.file_of(typer.tpd.span(file));
        let imported = imports::imported_members(typer, file);
        let registered = Registered::new(typer, file);
        let Some((source, base)) = typer.files.sources.get(index) else { continue };
        let mut extractor = Extractor {
            u: &mut *typer.u,
            tpd: &typer.tpd,
            names: &*typer.names,
            source,
            base: *base,
            symbols: SymbolNames::new(
                typer.syms.selves.values().copied(),
                constructors::constructor_starts(&typer.tpd, file),
            ),
            scopes: Scopes::new(registered.overridden.clone()),
            occurrences: Vec::new(),
            generated: FxHashSet::default(),
            selves: FxHashSet::default(),
            local_bodies: FxHashMap::default(),
            imported,
            end_marked: &end_marked,
            registered,
            synthetics: synthetics::Synthetics::new(&typer.syms.flags),
        };
        extractor.traverse(file);
        extractor.register_fake_symbols();
        let (items, symbols, file) = (extractor.occurrences, extractor.registered.infos, source.name.clone());
        out.push(Occurrences { file, items, symbols, synthetics: extractor.synthetics.found });
    }
    out
}

/// The extraction of one source file's occurrences.
struct Extractor<'a> {
    u: &'a mut Universe,
    tpd: &'a Tpd,
    names: &'a Names,
    source: &'a SourceFile,
    /// The offset the source file starts at among the unit's sources.
    base: Offset,
    symbols: SymbolNames,
    scopes: Scopes,
    occurrences: Vec<SymbolOccurrence>,
    /// The occurrences found so far, each kept once.
    generated: FxHashSet<SymbolOccurrence>,
    /// The self definitions of the templates traversed.
    selves: FxHashSet<TNodeId>,
    /// The right-hand sides of the synthetic local definitions lifted out of calls.
    local_bodies: FxHashMap<SymbolId, TNodeId>,
    /// The term members each import selector imports.
    imported: FxHashMap<TNodeId, Vec<imports::Imported>>,
    end_marked: &'a EndMarked,
    registered: Registered,
    synthetics: synthetics::Synthetics<'a>,
}

impl Extractor<'_> {
    /// Finds the definitions and references in `t`, the annotations of a definition first
    /// (dotty's `traverse`).
    fn traverse(&mut self, t: TNodeId) {
        let tpd = self.tpd;
        if let (
            Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. } | Tree::Bind { .. },
            Some(sym),
        ) = (tpd.tree(t), tpd.sym(t))
        {
            self.definition_annotations_of(t, sym);
        }
        match *tpd.tree(t) {
            Tree::PackageDef { pid, stats } => {
                self.traverse_list(stats);
                self.package_definition(pid);
            }
            Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. } | Tree::Bind { .. } => {
                self.named_def(t)
            }
            Tree::Template { .. } => self.template(t),
            Tree::Apply { fun, args } if self.tree_symbol(fun).is_some() => self.apply(t, fun, args),
            Tree::TypeApply { .. } => self.type_apply(t),
            Tree::Assign { lhs, rhs } => self.assign(lhs, rhs),
            Tree::Ident { name } => self.ident(t, name),
            Tree::Select { qualifier, .. } => self.select(t, qualifier),
            Tree::Import { expr, export: true, .. } => self.traverse(expr),
            Tree::Import { expr, selectors, .. } => self.import(t, expr, selectors),
            Tree::Inlined { call, .. } => call.into_iter().for_each(|c| self.traverse(c)),
            Tree::TypeTree { .. } => self.type_tree(t),
            Tree::Block { stats, expr } if self.is_probably_lifted(stats) => {
                tpd.items(stats).iter().for_each(|&s| self.traverse_children(s));
                self.traverse(expr);
            }
            _ => self.traverse_children(t),
        }
        self.end_marker(t);
    }

    fn traverse_children(&mut self, t: TNodeId) {
        self.tpd.children(t).into_iter().for_each(|c| self.traverse(c));
    }

    fn traverse_list(&mut self, l: List) {
        self.tpd.items(l).iter().for_each(|&c| self.traverse(c));
    }

    /// Defines the package of package clause `pid` after the references in its qualifier, unless
    /// it is the empty or the root package.
    fn package_definition(&mut self, pid: TNodeId) {
        let span = self.tpd.span(pid);
        let Some(sym) = self.tpd.sym(pid).filter(|_| has_length(span)) else { return };
        let at = match *self.tpd.tree(pid) {
            Tree::Select { qualifier, .. } => {
                self.traverse(qualifier);
                self.select_span(pid)
            }
            _ => span,
        };
        self.register_definition(sym, at, None, SymbolKinds::default());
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
        self.definition_annotations(ctor);
        self.constructor_params(constr, body);
        let at = self.name_span(constr, ctor);
        self.registered.primaries.insert(ctor);
        let at = Span::new(at.start(), at.start(), at.start());
        self.register_definition(ctor, at, Some(true), SymbolKinds::default());
    }

    /// Records an occurrence of `symbol` at `span` in `role` unless recorded before (dotty's
    /// `registerOccurrence`).
    fn occurrence(&mut self, span: Span, symbol: String, role: i32) {
        if !span.exists() || span.is_in_other_source() || symbol.is_empty() {
            return;
        }
        let range = Range::of(span, self.source, self.base);
        let occurrence = SymbolOccurrence { range, symbol, role };
        if self.generated.insert(occurrence.clone()) {
            self.occurrences.push(occurrence);
        }
    }
}

/// Determines whether `span` exists and is not empty (dotty's `hasLength`).
fn has_length(span: Span) -> bool {
    span.exists() && span.start() != span.end()
}
