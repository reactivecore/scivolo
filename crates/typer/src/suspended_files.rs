//! Files of a unit suspended for the macros of the run they call, left out while the others
//! compile, as dotty's run goes on without its suspended units.

use crate::inlining::SUSPENDED;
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

    /// Takes the refusals out of `refused` if `keeps_suspended` is set and each of them suspends
    /// a file, there are no type errors and some file of `files` is left or has an outline; with
    /// the package clause of the files left of unit `typed`. Else `typed` and none. A file left out
    /// while it was typed is pickled into the outlines if each of its suspended calls expands to
    /// the declared type of the inline calls around it, so that its declarations are those of its
    /// later run.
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
        let outlined: Vec<TNodeId> =
            files.iter().copied().filter(|f| self.outlines_typed(typer, f, &kept)).collect();
        self.pickle_outlines(typer, &outlined);
        if kept.is_empty() && self.outlines.is_empty() {
            return (typed, Vec::new());
        }
        (root_package(typer, &kept), std::mem::take(&mut self.refused))
    }

    /// Determines whether file `f`, left out of `kept` while it was typed, gets an outline: it has
    /// none yet, each refusal in it is the plain suspension of a macro call, and none of its
    /// suspended calls is in `Typer::retyping_suspensions`.
    fn outlines_typed(&self, typer: &Typer, f: &TNodeId, kept: &[TNodeId]) -> bool {
        let file = typer.file_of(typer.tpd.span(*f));
        let outlined: FxHashSet<SymbolId> = self.outlines.iter().map(|p| p.class).collect();
        let mut refusals = self.refused.iter().filter(|r| typer.file_of(r.at) == file);
        !kept.contains(f)
            && !typer.retyping_suspensions.contains(&file)
            && refusals.all(|r| r.text == SUSPENDED.text)
            && classes_in(typer, &[*f]).is_disjoint(&outlined)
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
