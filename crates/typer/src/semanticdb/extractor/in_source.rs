// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ExtractSemanticDB.scala
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala
//   compiler/src/dotty/tools/dotc/ast/Trees.scala

//! Definitions recorded where their names are written.

use super::Extractor;
use super::excluded::is_anonymous_class;
use crate::semanticdb::occurrences::DEFINITION;
use crate::tpd::{TNodeId, Tree};
use syntax::ast::Span;
use tasty::tags::SYNTHETIC;
use tasty::{SymbolId, Universe};

/// The keyword that starts an end marker.
const END: &str = "end";

impl Extractor<'_> {
    /// Records definition `sym` at `span`, if its name is there or it is an anonymous class, and
    /// names it; `primary` tells a constructor if it is the primary one (dotty's
    /// `registerDefinition`).
    pub fn register_definition(&mut self, sym: SymbolId, span: Span, primary: Option<bool>) {
        let symbol = self.symbols.name(self.u, sym, span.exists().then(|| span.start()));
        if self.name_present(sym, span, primary) || is_anonymous_class(self.u, sym) {
            self.occurrence(span, symbol, DEFINITION);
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
        let sym = match *self.tpd.tree(t) {
            Tree::PackageDef { pid, .. } => self.tpd.sym(pid),
            Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. } | Tree::Bind { .. } => {
                self.tpd.sym(t)
            }
            _ => None,
        };
        let Some(sym) = sym else { return };
        let name = if self.u.is_constructor(sym) { names::nme::THIS } else { source_name(self.u, sym) };
        let (span, len) = (self.tpd.span(t), name.len() as u32);
        if !span.exists() || span.end() < span.start() + len {
            return;
        }
        let start = span.end() - len;
        let before = self.source.text.get(..(start - self.base) as usize).unwrap_or_default();
        let marker = before.trim_end_matches([' ', '\t']);
        let line = marker.strip_suffix(END).filter(|_| marker.len() < before.len());
        if line.is_some_and(|l| l.trim_end_matches([' ', '\t']).ends_with('\n')) {
            let at = Span::new(start, span.end(), start);
            if self.name_present(sym, at, None) {
                self.use_guarded(None, sym, at);
            }
        }
    }

    /// Determines the span of the name of definition `t` of `sym`: at its point, empty if it is
    /// synthetic; `this` for a constructor (dotty's `NamedDefTree.nameSpan`).
    pub fn name_span(&self, t: TNodeId, sym: SymbolId) -> Span {
        let span = self.tpd.span(t);
        let point = span.point();
        if !span.exists() || span.is_synthetic() || self.u.symbol(sym).flags.has(SYNTHETIC) {
            return if span.exists() { Span::new(point, point, point) } else { span };
        }
        let len = match self.u.is_constructor(sym) {
            true => names::nme::THIS.len(),
            false if self.u.is_package_object(sym) => {
                source_name(self.u, self.u.symbol(sym).owner.unwrap_or(sym)).len()
            }
            false => source_name(self.u, sym).len(),
        };
        Span::new(point, point + len as u32, point)
    }
}

/// The name of `sym` as written: an object's without the `$` of its class, a qualified name's
/// last part (dotty's `stripModuleClassSuffix.lastPart`).
pub fn source_name(u: &Universe, sym: SymbolId) -> &str {
    let name = u.symbol(sym).name.as_str();
    let name = if u.is_module_class(sym) { name.strip_suffix('$').unwrap_or(name) } else { name };
    name.rsplit('.').next().unwrap_or(name)
}
