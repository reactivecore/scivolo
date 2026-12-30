//! Pickling the typed files of a unit into TASTy before their inline calls expand.

use crate::pickle::{FileAttributes, FileFacts, Pickled, QuoteSource, pickle_file};
use crate::tpd::TNodeId;
use crate::{Refusal, RefusalKind, Typer, Units};
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::SymbolId;

impl<S> Units<S> {
    /// Pickles the top-level classes of typed source files `files` of `typer.files` into `out` if
    /// `pickles_tasty`; a refusal at each file refused, or in `unpickled` if set, none for an
    /// internal one (`ERROR_TYPE`) while another file is refused or has type errors. Files another
    /// process compiles are not pickled.
    pub fn pickle_files(&mut self, typer: &mut Typer, files: &[TNodeId], out: &mut Vec<Pickled>) {
        if !self.pickles_tasty {
            return;
        }
        let sources = std::mem::take(&mut typer.files.sources);
        let outer = typer.u.profile_at(tasty::Place::of("pickling"));
        self.pickle_sources(typer, &sources, files, out);
        typer.u.profile_at(outer);
        typer.files.sources = sources;
    }

    /// Pickles the top-level classes of the suspended files of `declared_files` among `files` into
    /// `outlines` if `pickles_tasty`: their TASTy declares their classes to a macro runner that
    /// lowers TASTy. A file that cannot be pickled has none.
    pub fn pickle_outlines(&mut self, typer: &mut Typer, files: &[TNodeId]) {
        let declared = self.declared_files(typer, files).filter(|_| self.pickles_tasty);
        let kept = self.files_left(typer, files).unwrap_or_default();
        let suspended: Vec<TNodeId> = declared.into_iter().flatten().filter(|f| !kept.contains(f)).collect();
        if suspended.is_empty() {
            return;
        }
        let sources = std::mem::take(&mut typer.files.sources);
        let outer = typer.u.profile_at(tasty::Place::of("pickling"));
        let doc_comments = doc_comments(typer);
        for f in suspended {
            let mut pickled = Vec::new();
            if pickle_one(typer, &sources, f, (&doc_comments, &mut pickled)).is_ok() {
                self.outlines.extend(pickled);
            }
        }
        typer.u.profile_at(outer);
        typer.files.sources = sources;
    }

    fn pickle_sources(
        &mut self,
        typer: &mut Typer,
        sources: &[(syntax::source::SourceFile, syntax::source::Offset)],
        files: &[TNodeId],
        out: &mut Vec<Pickled>,
    ) {
        let others_fail = typer.diags.has_errors() || !self.refused.is_empty();
        let doc_comments = doc_comments(typer);
        for &f in files {
            if typer.files.stubbed.binary_search(&typer.file_of(typer.tpd.span(f))).is_ok() {
                continue;
            }
            let Err((at, what)) = pickle_one(typer, sources, f, (&doc_comments, out)) else { continue };
            if what.kind == RefusalKind::Internal && others_fail {
                continue;
            }
            let text = format!("pickling {} into TASTy", what.text);
            match &mut self.unpickled {
                Some(unpickled) => unpickled.push((at, text)),
                None => self.refused.push(crate::Recorded::new(at, text)),
            }
        }
    }
}

/// Collects the span of the doc comment of each definition that has one.
fn doc_comments(typer: &Typer) -> FxHashMap<SymbolId, Span> {
    let documented = typer.ast.doc_comments().filter_map(|(md, c)| Some((*typer.syms.by_tree.get(&md)?, c)));
    documented.collect()
}

/// Pickles the top-level classes of typed source file `f` of `sources` into `out`, with the doc
/// comments of the definitions `doc_comments` has.
fn pickle_one(
    typer: &mut Typer,
    sources: &[(syntax::source::SourceFile, syntax::source::Offset)],
    f: TNodeId,
    (doc_comments, out): (&FxHashMap<SymbolId, Span>, &mut Vec<Pickled>),
) -> Result<(), (Span, Refusal)> {
    let at = typer.tpd.span(f);
    let index = typer.file_of(at);
    typer.enter_file(index);
    typer.u.profile_at(tasty::Place::file("pickling", index));
    let Some((file, base)) = sources.get(index) else {
        return Err((at, "a file without its source".into()));
    };
    let cfg = typer.files.cfgs.get(index);
    let scala2 = cfg.map_or(typer.scala2, |c| c.source_version.is_scala2());
    let compact_annotations = cfg.map_or(!scala2, |c| c.source_version.enables_compact_annotation());
    let features = cfg.map_or(typer.features, |c| c.features);
    let attributes =
        FileAttributes { scala2, explicit_nulls: typer.explicit_nulls, features, compact_annotations };
    let mut source = QuoteSource::of(file.tasty_path().to_owned(), file, *base);
    source.others = sources.iter().filter(|(_, b)| b != base).map(|(f, b)| (f, *b)).collect();
    let annotations = typer.with_child_annotations(f).map_err(|r| (at, r))?;
    let cx = (&mut *typer.u, &mut typer.tpd, &mut *typer.names);
    let facts = FileFacts { attributes, annotations: &annotations, doc_comments };
    let pickled = pickle_file(cx, f, &source, facts);
    out.extend(pickled.map_err(|(span, r)| (if typer.file_of(span) == index { span } else { at }, r))?);
    Ok(())
}
