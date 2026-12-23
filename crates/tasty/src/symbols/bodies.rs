//! What reading method bodies needs of a loaded file beyond its symbols: the spans of its trees
//! the signatures of its signed names and its doc comments, decoded from the file again on first
//! use.

use super::{Error, FileId, SymbolId, Universe};
use crate::Tasty;
use crate::comments::decode_comments;
use crate::names::{Name, NameRef, ParamSig};
use crate::positions::{SourceChange, TastySpan, decode_positions, sources};
use rustc_hash::FxHashMap;

pub struct BodyInfo {
    spans: FxHashMap<u32, TastySpan>,
    /// The source path, a name reference, of each tree that changes the source.
    sources: FxHashMap<u32, u32>,
    /// The parameter part of each signed name (dotty's `Signature.paramsSig`): the number of
    /// type parameters of a clause, or the erased class name of a value parameter.
    signatures: FxHashMap<u32, Vec<String>>,
    /// The raw doc comment of each definition that pickled one.
    comments: FxHashMap<u32, String>,
}

impl BodyInfo {
    /// The span pickled for the tree at address `addr`.
    pub fn span(&self, addr: u32) -> Option<TastySpan> {
        self.spans.get(&addr).copied()
    }

    /// The source path, a name reference, that the tree at address `addr` changes to, if it
    /// changes the source (dotty's `sourcePathAt`).
    pub fn source_change(&self, addr: u32) -> Option<u32> {
        self.sources.get(&addr).copied()
    }

    /// The parameter signature of name `name`, if it is a signed name.
    pub fn signature(&self, name: NameRef) -> Option<&[String]> {
        self.signatures.get(&name.0).map(Vec::as_slice)
    }
}

impl Universe {
    /// The spans and signatures of loaded file `file`.
    pub fn body_info(&self, file: FileId) -> Result<&BodyInfo, Error> {
        let loaded = self.loaded(file);
        loaded.body_info().as_ref().map_err(|e| Error::Corrupt(loaded.path.clone(), e.clone()))
    }

    /// The point, else the start, of the span pickled for the tree defining loaded symbol `s`.
    pub fn pickled_point(&mut self, s: SymbolId) -> Option<u32> {
        let span = self.pickled_span(s)?;
        Some(span.point.unwrap_or(span.start))
    }

    /// The span pickled for the tree defining loaded symbol `s`.
    pub fn pickled_span(&mut self, s: SymbolId) -> Option<TastySpan> {
        let (file, id) = self.symbol(s).tree?;
        let addr = self.file(file).0.node(id).addr;
        self.body_info(file).ok()?.span(addr)
    }

    /// Finds the raw doc comment pickled for the tree defining loaded symbol `s`, if any; none if
    /// its file pickled no comment at all, as the frontend's files.
    pub fn pickled_comment(&mut self, s: SymbolId) -> Option<Option<String>> {
        let (file, id) = self.symbol(s).tree?;
        let addr = self.file(file).0.node(id).addr;
        let comments = &self.body_info(file).ok()?.comments;
        (!comments.is_empty()).then(|| comments.get(&addr).cloned())
    }
}

impl BodyInfo {
    pub fn decode(bytes: &[u8]) -> crate::Result<BodyInfo> {
        let tasty = Tasty::parse(bytes)?;
        let (spans, sources) = match tasty.section("Positions") {
            Some(s) => (decode_positions(s.bytes)?, sources(s.bytes)?),
            None => (FxHashMap::default(), Vec::new()),
        };
        let sources = sources.into_iter().map(|SourceChange { addr, path }| (addr, path)).collect();
        let signatures = tasty
            .names
            .iter()
            .filter_map(|(r, n)| match n {
                Name::Signed { params, .. } => {
                    let shown = params.iter().map(|p| match p {
                        ParamSig::TypeParams(n) => n.to_string(),
                        ParamSig::Term(t) => tasty.names.show(*t),
                    });
                    Some((r.0, shown.collect()))
                }
                _ => None,
            })
            .collect();
        let comments = match tasty.section("Comments") {
            Some(s) => decode_comments(s.bytes)?,
            None => FxHashMap::default(),
        };
        Ok(BodyInfo { spans, sources, signatures, comments })
    }
}
