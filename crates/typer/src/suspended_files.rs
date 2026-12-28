//! Files of a unit suspended for the macros of the run they call, left out while the others
//! compile, as dotty's run goes on without its suspended units.

use crate::kept_files::root_package;
use crate::pickle::Pickled;
use crate::sbt::{ClassHashes, ExtractDependencies};
use crate::tpd::{TNodeId, Tree};
use crate::typer::RefusalKind;
use crate::{Recorded, Typer, Units};
use rustc_hash::FxHashSet;
use tasty::SymbolId;

/// Determines whether `r`, recorded while file `file` was typed, suspends that file.
pub fn suspends(typer: &Typer, r: &Recorded, file: usize) -> bool {
    is_suspension(r) && typer.file_of(r.at) == file
}

/// Determines whether `r` suspends the file it lies in.
fn is_suspension(r: &Recorded) -> bool {
    r.kind == RefusalKind::Suspended && r.at.exists() && !r.at.is_in_other_source()
}

impl<S> Units<S> {
    /// Determines whether the first `typed` refusals each suspend the file that was being typed
    /// when it was recorded: a file suspended while another one was typed may have left a
    /// definition the other uses without its type.
    pub fn suspend_own_files(&self, typed: usize) -> bool {
        self.refused[..typed].iter().all(is_suspension) && typed == self.own_file_suspensions
    }

    /// Lists the files suspended, none if nothing is refused; `None` if a refusal suspends no file or
    /// the files left are not compiled on.
    pub fn suspended_files(&self, typer: &Typer) -> Option<Vec<usize>> {
        let compiled_on = self.refused.is_empty() || self.keeps_suspended;
        (compiled_on && self.refused.iter().all(is_suspension))
            .then(|| self.refused.iter().map(|r| typer.file_of(r.at)).collect())
    }

    /// Determines whether `keeps_suspended` is set, each refusal so far suspends the file that was
    /// being typed and there are no type errors.
    pub fn only_suspends(&self, typer: &Typer) -> bool {
        self.keeps_suspended && self.suspend_own_files(self.refused.len()) && !typer.diags.has_errors()
    }

    /// Lists the files of `files` whose declarations are final: those left (`files_left`), and the
    /// suspended ones that are not `undeclared`, each of whose suspended calls expands to the
    /// declared type of the inline calls around it. What a class makes of a class it extends or
    /// uses in such a suspended file is read from that file's trees, as the phases of dotty derive
    /// it from the symbols of any unit of the run.
    pub fn declared_files(&self, typer: &Typer, files: &[TNodeId]) -> Option<Vec<TNodeId>> {
        let kept = self.files_left(typer, files)?;
        let Some(undeclared) = &self.undeclared else { return Some(kept) };
        let suspensions = self.refused.iter().filter(|r| is_suspension(r));
        let suspended: FxHashSet<usize> =
            suspensions.map(|r| typer.file_of(r.at)).filter(|file| !undeclared.contains(file)).collect();
        let is_suspended = |f: TNodeId| suspended.contains(&typer.file_of(typer.tpd.span(f)));
        Some(files.iter().copied().filter(|f| kept.contains(f) || is_suspended(*f)).collect())
    }

    /// `typed` if its files `files` are all `declared_files`, else a package clause of those.
    pub fn declared_root(&self, typer: &mut Typer, typed: TNodeId, files: &[TNodeId]) -> Option<TNodeId> {
        let declared = self.declared_files(typer, files).filter(|d| !d.is_empty())?;
        Some(match declared.len() == files.len() {
            true => typed,
            false => root_package(typer, &declared),
        })
    }

    /// Takes the refusals out of `refused` if `keeps_suspended` is set and each of them suspends
    /// a file, there are no type errors and some file of `files` is left or has an outline; with
    /// the package clause of the `declared_files` of unit `typed`, empty if no file is left. Else
    /// `typed` and none.
    pub fn without_suspended(
        &mut self,
        typer: &mut Typer,
        typed: TNodeId,
        files: &[TNodeId],
    ) -> (TNodeId, Vec<Recorded>) {
        let only_suspended = self.refused.iter().all(is_suspension);
        if !self.keeps_suspended || self.refused.is_empty() || !only_suspended || typer.diags.has_errors() {
            return (typed, Vec::new());
        }
        let Some(kept) = self.files_left(typer, files) else { return (typed, Vec::new()) };
        if kept.is_empty() && self.outlines.is_empty() {
            return (typed, Vec::new());
        }
        let lowered = match kept.is_empty() {
            true => kept,
            false => self.declared_files(typer, files).unwrap_or(kept),
        };
        (root_package(typer, &lowered), std::mem::take(&mut self.refused))
    }

    /// Forgets what pickling and the extraction of the dependencies and SemanticDB occurrences
    /// learnt of files `left_out`, suspended after it: their classes' TASTy in `out.0`, kept as
    /// outlines, their API hashes in `out.1`, what they depend on and their occurrences.
    pub fn forget_left_out(
        &mut self,
        typer: &Typer,
        left_out: &[TNodeId],
        (pickles, apis): (&mut Vec<Pickled>, &mut Vec<ClassHashes>),
        deps: Option<&mut ExtractDependencies>,
    ) {
        if left_out.is_empty() {
            return;
        }
        let classes = classes_in(typer, left_out);
        let (left, kept) = std::mem::take(pickles).into_iter().partition(|p| classes.contains(&p.class));
        *pickles = kept;
        self.outlines.extend::<Vec<Pickled>>(left);
        crate::sbt::forget_apis(typer.u, apis, &classes);
        if let Some(deps) = deps {
            deps.forget(&classes);
        }
        let sources = &typer.files.sources;
        let file_name = |&f: &TNodeId| sources.get(typer.file_of(typer.tpd.span(f))).map(|(s, _)| &s.name);
        let names: Vec<&String> = left_out.iter().filter_map(file_name).collect();
        self.occurrences.retain(|o| !names.contains(&&o.file));
    }
}

/// Collects the classes, traits and objects defined in trees `trees`.
fn classes_in(typer: &Typer, trees: &[TNodeId]) -> FxHashSet<SymbolId> {
    let tpd = &typer.tpd;
    let mut classes = FxHashSet::default();
    let mut todo = trees.to_vec();
    while let Some(t) = todo.pop() {
        if let (Tree::TypeDef { rhs, .. }, Some(s)) = (tpd.tree(t), tpd.sym(t))
            && matches!(tpd.tree(*rhs), Tree::Template { .. })
        {
            classes.insert(s);
        }
        todo.extend(tpd.children(t).iter());
    }
    classes
}
