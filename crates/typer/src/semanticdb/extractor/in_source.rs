// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ExtractSemanticDB.scala
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala
//   compiler/src/dotty/tools/dotc/ast/Trees.scala

//! Definitions recorded where their names are written.

use super::Extractor;
use super::excluded::is_anonymous_class;
use crate::Typer;
use crate::semanticdb::infos::SymbolKinds;
use crate::semanticdb::occurrences::DEFINITION;
use crate::tpd::{TNodeId, Tree};
use rustc_hash::FxHashSet;
use syntax::ast::{self, Attrs, Span};
use syntax::source::Offset;
use tasty::tags::SYNTHETIC;
use tasty::{Kind, SymbolId, Universe};

/// The definitions and package clauses of a unit that an end marker closes (dotty's
/// `HasEndMarker`).
#[derive(Default)]
pub struct EndMarked {
    /// The symbols of the definitions.
    defs: FxHashSet<SymbolId>,
    /// Where the package clauses end.
    packages: FxHashSet<Offset>,
}

impl EndMarked {
    /// Finds the definitions and package clauses of the unit `typer` typed that an end marker
    /// closes.
    pub fn of(typer: &Typer) -> EndMarked {
        let mut out = EndMarked::default();
        for id in typer.ast.with_attrs(Attrs::HAS_END_MARKER) {
            match typer.ast.tree(id) {
                ast::Tree::PackageDef { .. } => _ = out.packages.insert(typer.ast.span(id).end()),
                _ => out.defs.extend(typer.syms.by_tree.get(&id).copied()),
            }
        }
        out
    }
}

impl Extractor<'_> {
    /// Records definition `sym` at `span`, if its name is there or it is an anonymous class, and
    /// names it and records its information with `kinds` unless it is a package; `primary` tells
    /// a constructor if it is the primary one (dotty's `registerDefinition`).
    pub fn register_definition(
        &mut self,
        sym: SymbolId,
        span: Span,
        primary: Option<bool>,
        kinds: SymbolKinds,
    ) {
        let start = span.exists().then(|| span.start());
        let symbol = self.symbols.name(self.u, sym, start);
        if self.name_present(sym, span, primary) || is_anonymous_class(self.u, sym) {
            self.occurrence(span, symbol, DEFINITION);
        }
        if self.u.symbol(sym).kind != Kind::Package {
            self.register_symbol(sym, kinds, start);
        }
    }

    /// Determines whether the source text at `span`, without enclosing backquotes, is the name of
    /// `sym`: of a package object its package's, of an object's class the object's; `this` or any
    /// text of a constructor `primary` tells is primary (dotty's `namePresentInSource`).
    pub fn name_present(&self, sym: SymbolId, span: Span, primary: Option<bool>) -> bool {
        if !span.exists() || span.is_in_other_source() {
            return false;
        }
        let text = self.source.text.as_bytes();
        let (mut start, mut end) = ((span.start() - self.base) as usize, (span.end() - self.base) as usize);
        if end > start && text.get(end - 1) == Some(&b'`') {
            (start, end) = (start + 1, end - 1);
        }
        let in_source = self.source.text.get(start..end).unwrap_or_default();
        if self.u.is_constructor(sym) {
            return primary == Some(true) || in_source == names::nme::THIS;
        }
        let target = match self.u.is_package_object(sym) {
            true => self.u.symbol(sym).owner.unwrap_or(sym),
            false => sym,
        };
        in_source == source_name(self.u, target)
    }

    /// Records the name in the end marker that closes definition or package clause `t`, if it has
    /// one, as a reference of its symbol (dotty's `WithEndMarker.endSpan`).
    pub fn end_marker(&mut self, t: TNodeId) {
        let span = self.tpd.span(t);
        let sym = match *self.tpd.tree(t) {
            Tree::PackageDef { pid, .. } if self.end_marked.packages.contains(&span.end()) => {
                self.tpd.sym(pid)
            }
            Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. } => {
                self.tpd.sym(t).filter(|s| self.end_marked.defs.contains(s))
            }
            _ => None,
        };
        let Some(sym) = sym else { return };
        let len = self.written_name(sym).len() as u32;
        if !span.exists() || span.end() < span.start() + len {
            return;
        }
        let at = Span::new(span.end() - len, span.end(), span.end() - len);
        if self.name_present(sym, at, None) {
            self.use_guarded(None, sym, at);
        }
    }

    /// Determines the span of the name of definition `t` of `sym`: at its point, empty if it is
    /// synthetic; `this` for a constructor; of a pattern variable at its start, also if synthetic
    /// (dotty's `NamedDefTree.nameSpan`, `Bind.nameSpan`).
    pub fn name_span(&self, t: TNodeId, sym: SymbolId) -> Span {
        let span = self.tpd.span(t);
        if let Tree::Bind { name, .. } = *self.tpd.tree(t)
            && span.exists()
        {
            let end = span.start() + self.names.text(name.name).len() as u32;
            return Span::new(span.start(), end, span.start());
        }
        let point = span.point();
        if !span.exists() || span.is_synthetic() || self.u.symbol(sym).flags.has(SYNTHETIC) {
            return if span.exists() { Span::new(point, point, point) } else { span };
        }
        let len = self.written_name(sym).len();
        Span::new(point, point + len as u32, point)
    }

    /// Determines the name that definition `sym` is written with: `this` for a constructor, its
    /// package's for a package object, else `source_name`.
    fn written_name(&self, sym: SymbolId) -> &str {
        match self.u.is_constructor(sym) {
            true => names::nme::THIS,
            false if self.u.is_package_object(sym) => {
                source_name(self.u, self.u.symbol(sym).owner.unwrap_or(sym))
            }
            false => source_name(self.u, sym),
        }
    }
}

/// The name of `sym` as written: an object's without the `$` of its class, a qualified name's
/// last part (dotty's `stripModuleClassSuffix.lastPart`).
pub fn source_name(u: &Universe, sym: SymbolId) -> &str {
    let name = u.symbol(sym).name.as_str();
    let name = if u.is_module_class(sym) { name.strip_suffix('$').unwrap_or(name) } else { name };
    name.rsplit('.').next().unwrap_or(name)
}
