// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//   compiler/src/dotty/tools/dotc/core/Symbols.scala
//! `Symbol.pos`.

use super::{Answer, Refusal};
use crate::host::Host;
use syntax::ast::Span;
use syntax::source::Sources;
use tasty::{ClassOrigin, FileId, Kind, NodeId, SymbolId};

/// The refusal of the position of a symbol whose source is not known.
const UNKNOWN: Refusal = Refusal::gap("Symbol.pos of a symbol without a known source");

impl Host {
    /// Answers `Symbol.pos`, an empty position: at the name of the definition of `s` in the run's
    /// sources, in those of a macro's earlier run or in a quote, at the start of a pattern
    /// `s @ p`; for the symbol of the splice, that of its owner, for a constructor proxy, that of
    /// its class or constructor; at the start of its source for a library's symbol, of its
    /// owner's for one the macro made without a definition; none for a symbol that
    /// `has_no_source`. Refused for a symbol of a Java source.
    pub fn symbol_pos(&mut self, s: SymbolId) -> Answer {
        let s = if self.made.macro_owner == Some(s) { self.owner } else { s };
        if let Some(point) = self.u.definition_point(s) {
            return self.located(Span::at(point));
        }
        if let Some(proxied) = self.proxied(s) {
            return self.symbol_pos(proxied);
        }
        if self.has_no_source(s) {
            return Ok((Vec::new(), None));
        }
        let read = self.u.symbol(s).tree;
        if let Some((file, tree)) = read.filter(|(f, _)| !self.made.quote_files.values().any(|q| q == f)) {
            return self.class_path_pos(s, file, tree);
        }
        if let Some(def) = self.definition(s).filter(|&d| self.tpd.span(d).exists()) {
            return self.pos_in(def, Span::at(self.tpd.span(def).point()));
        }

        let mut owners = std::iter::successors(self.u.symbol(s).owner, |&o| self.u.symbol(o).owner);
        let point = owners.find_map(|o| self.u.definition_point(o)).ok_or(UNKNOWN)?;
        let sources = Sources::new(&self.sources).map_err(|_| "sources of more than 1 GiB")?;
        self.located(Span::at(sources.files()[sources.index(point)].0))
    }

    /// Determines whether `s` is a package, defined in a class file without TASTy or one of the
    /// compiler's own definitions in package `scala`, as `Any` and `Function30`.
    fn has_no_source(&self, s: SymbolId) -> bool {
        let top = self.top_level(s);
        match self.u.class_origin(top) {
            _ if self.u.symbol(top).kind == Kind::Package => true,
            Some(ClassOrigin::Jdk) => true,
            Some(ClassOrigin::Entry { .. }) => self.u.is_from_classfile(top),
            Some(ClassOrigin::JavaSource | ClassOrigin::EarlierRun) => false,
            None if self.u.symbol(top).tree.is_some() => false,
            None => {
                let owner = self.u.symbol(top).owner;
                self.u.is_scala2(top) || owner == self.u.package(names::nme::SCALA)
            }
        }
    }

    /// Answers the position of `s`, defined by `tree` of TASTy file `file` of the class path: the
    /// one the file records if an earlier run compiled it, else the start of its source, as
    /// dotty reads libraries without positions.
    fn class_path_pos(&mut self, s: SymbolId, file: FileId, tree: NodeId) -> Answer {
        self.u.file_source(file).ok_or(UNKNOWN)?;
        let mut point = 0;
        if self.in_earlier_run(s) {
            let addr = self.u.file(file).0.node(tree).addr;
            let span = self.u.body_info(file).ok().and_then(|i| i.span(addr)).ok_or(UNKNOWN)?;
            point = span.point.unwrap_or(span.start) as i32;
        }
        self.made.symbol_files.insert(file);
        let number = self.sources.len() as u32 + file.0;
        Ok((vec![number as i32, point, point, point], None))
    }
}
