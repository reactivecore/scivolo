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
use syntax::ast::Span;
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

    /// Takes the refusals out of `refused` if `keeps_suspended` is set and each of them suspends
    /// a file, there are no type errors and some file of `files` is left; with the package clause
    /// of the files left of unit `typed`. Else `typed` and none. A file left out while it was
    /// typed is pickled into the outlines if each of its suspended calls expands to the declared
    /// type of the inline calls around it, so that its declarations are those of its later run.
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
        let Some(kept) = self.kept_files(typer, files) else { return (typed, Vec::new()) };
        let outlined: Vec<TNodeId> =
            files.iter().copied().filter(|f| self.outlines_typed(typer, f, &kept)).collect();
        self.pickle_outlines(typer, &outlined);
        (root_package(typer, &kept), std::mem::take(&mut self.refused))
    }

    /// Suspends each file of `files` that refers to a member of `Typer::half_typed`, as dotty
    /// suspends the unit that forces the member's completion, if the files are typed and each
    /// refusal so far suspends its own file; the values and methods of a file suspended so are
    /// half-typed too.
    pub fn suspend_readers(&mut self, typer: &Typer, files: &[TNodeId]) {
        if !self.keeps_suspended || typer.half_typed.is_empty() || !self.suspend_own_files(self.refused.len())
        {
            return;
        }
        let mut half_typed: FxHashSet<SymbolId> = typer.half_typed.iter().copied().collect();
        let mut suspended: FxHashSet<usize> = self.refused.iter().map(|r| typer.file_of(r.at)).collect();
        let file_of = |f: TNodeId| typer.file_of(typer.tpd.span(f));
        while let Some((f, at)) = files
            .iter()
            .filter(|&&f| !suspended.contains(&file_of(f)))
            .find_map(|&f| reference_in(typer, f, &half_typed).map(|at| (f, at)))
        {
            self.refused.push(SUSPENDED.at(at));
            self.own_file_suspensions += 1;
            suspended.insert(file_of(f));
            half_typed.extend(terms_in(typer, f));
        }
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

/// Finds the span of a reference to one of `symbols` in tree `t`.
fn reference_in(typer: &Typer, t: TNodeId, symbols: &FxHashSet<SymbolId>) -> Option<Span> {
    let tpd = &typer.tpd;
    let mut todo = vec![t];
    while let Some(t) = todo.pop() {
        if matches!(tpd.tree(t), Tree::Ident { .. } | Tree::Select { .. })
            && tpd.sym(t).is_some_and(|s| symbols.contains(&s))
        {
            return Some(tpd.span(t));
        }
        todo.extend(tpd.children(t).iter());
    }
    None
}

/// Collects the values and methods defined in tree `t`.
fn terms_in(typer: &Typer, t: TNodeId) -> Vec<SymbolId> {
    let tpd = &typer.tpd;
    let mut terms = Vec::new();
    let mut todo = vec![t];
    while let Some(t) = todo.pop() {
        if matches!(tpd.tree(t), Tree::ValDef { .. } | Tree::DefDef { .. }) {
            terms.extend(tpd.sym(t));
        }
        todo.extend(tpd.children(t).iter());
    }
    terms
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
