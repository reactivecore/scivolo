//! The files of a unit that no refusal or type error lies in.

use crate::finish::root_package;
use crate::tpd::TNodeId;
use crate::{Recorded, Typer, Units};
use syntax::diag::{Diagnostic, Level};

impl<S> Units<S> {
    /// The top-level trees among `files` of the files no refusal or type error lies in, none if a
    /// refusal or type error lies in no file, or there is no such file.
    pub fn kept_files(&self, typer: &Typer, files: &[TNodeId]) -> Option<Vec<TNodeId>> {
        let in_file = |&Recorded { at, .. }: &Recorded| {
            (at.exists() && !at.is_in_other_source()).then(|| typer.file_of(at))
        };
        let mut refused = self.refused.iter().map(in_file).collect::<Option<Vec<usize>>>()?;
        let errors = typer.diags.items.iter().filter(|d| d.level == Level::Error);
        let error_file = |d: &Diagnostic| d.offset.map(|o| typer.files.file_at(o));
        refused.extend(errors.map(error_file).collect::<Option<Vec<usize>>>()?);
        let kept: Vec<TNodeId> =
            files.iter().copied().filter(|&f| !refused.contains(&typer.file_of(typer.tpd.span(f)))).collect();
        (!kept.is_empty()).then_some(kept)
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
