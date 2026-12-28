//! The files of a unit that no refusal or type error lies in.

use crate::tpd::{TNodeId, Tree};
use crate::{Recorded, Typer, Units};
use syntax::ast::Span;
use syntax::diag::{Diagnostic, Level};

/// Wraps typed source files `files` in a package clause of the root package.
pub fn root_package(typer: &mut Typer, files: &[TNodeId]) -> TNodeId {
    let root = typer.u.root();
    let tpe = typer.u.intern_type(tasty::Type::Package(root));
    let name = syntax::ast::TName { name: typer.names.intern(names::nme::ROOT_PKG), is_type: false };
    let pid = typer.tpd.node(Tree::Ident { name }, Span::NONE, Some(tpe), Some(root));
    let stats = typer.tpd.list(files);
    typer.tpd.node(Tree::PackageDef { pid, stats }, Span::NONE, Some(tpe), None)
}

impl<S> Units<S> {
    /// The top-level trees among `files` of the files no refusal or type error lies in, none if a
    /// refusal or type error lies in no file, or there is no such file.
    pub fn kept_files(&self, typer: &Typer, files: &[TNodeId]) -> Option<Vec<TNodeId>> {
        self.files_left(typer, files).filter(|kept| !kept.is_empty())
    }

    /// `kept_files`, empty if a refusal or type error lies in each of `files`.
    pub fn files_left(&self, typer: &Typer, files: &[TNodeId]) -> Option<Vec<TNodeId>> {
        let in_file = |&Recorded { at, .. }: &Recorded| {
            (at.exists() && !at.is_in_other_source()).then(|| typer.file_of(at))
        };
        let mut refused = self.refused.iter().map(in_file).collect::<Option<Vec<usize>>>()?;
        let errors = typer.diags.items.iter().filter(|d| d.level == Level::Error);
        let error_file = |d: &Diagnostic| d.offset.map(|o| typer.files.file_at(o));
        refused.extend(errors.map(error_file).collect::<Option<Vec<usize>>>()?);
        let kept = files.iter().copied().filter(|&f| !refused.contains(&typer.file_of(typer.tpd.span(f))));
        Some(kept.collect())
    }

    /// `typed` if no refusal lies in its files `files`, else a package clause of the kept ones.
    pub fn kept_root(&self, typer: &mut Typer, typed: TNodeId, files: &[TNodeId]) -> Option<TNodeId> {
        let kept = self.kept_files(typer, files)?;
        Some(match kept.len() == files.len() {
            true => typed,
            false => root_package(typer, &kept),
        })
    }
}
