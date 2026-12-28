//! Files that read the definitions of a file suspended for a transparent macro of the run,
//! suspended with it, as dotty suspends the unit that completes such a definition.

use crate::inlining::SUSPENDED;
use crate::tpd::{TNodeId, Tree};
use crate::{Typer, Units};
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use tasty::{SymbolId, Type, TypeId, Universe};

impl<S> Units<S> {
    /// Suspends each file of `files` that refers, in a term or a type, to a definition of a file
    /// of `Typer::retyping_suspensions` or to a member of one, and adds it to them, round by round
    /// until a round finds no such file; only if each refusal so far suspends its own file. A file
    /// refused for more than the call itself, as an implicit candidate not tried, is one of them.
    pub fn suspend_readers(&mut self, typer: &mut Typer, files: &[TNodeId]) {
        if !self.keeps_suspended || !self.suspend_own_files(self.refused.len()) {
            return;
        }
        let undecided = self.refused.iter().filter(|r| r.text != SUSPENDED.text);
        let undecided: Vec<usize> = undecided.map(|r| typer.file_of(r.at)).collect();
        typer.retyping_suspensions.extend(undecided);
        if typer.retyping_suspensions.is_empty() {
            return;
        }
        let file_of = |typer: &Typer, f: TNodeId| typer.file_of(typer.tpd.span(f));
        let mut suspended: FxHashSet<usize> = self.refused.iter().map(|r| typer.file_of(r.at)).collect();
        let mut read = Read::default();
        let mut new: Vec<usize> = typer.retyping_suspensions.clone();
        while !new.is_empty() {
            let roots = files.iter().filter(|&&f| new.contains(&file_of(typer, f)));
            read.definitions.extend(roots.flat_map(|&f| definitions_in(typer, f)));
            read.mentions.clear();
            let open = files.iter().filter(|&&f| !suspended.contains(&file_of(typer, f)));
            let readers: Vec<(usize, Span)> =
                open.filter_map(|&f| read.reference_in(typer, f).map(|at| (file_of(typer, f), at))).collect();
            new.clear();
            for (file, at) in readers {
                if suspended.insert(file) {
                    self.refused.push(SUSPENDED.at(at));
                    self.own_file_suspensions += 1;
                    typer.retyping_suspensions.push(file);
                    new.push(file);
                }
            }
        }
    }
}

/// The definitions of suspended files whose readers are suspended, and which types mention them.
#[derive(Default)]
struct Read {
    definitions: FxHashSet<SymbolId>,
    mentions: FxHashMap<TypeId, bool>,
}

impl Read {
    /// Finds a tree in file `t` that refers to one of the definitions or has a type that mentions
    /// one; its span, or that of the tree around it that lies in the file if it is inlined code.
    fn reference_in(&mut self, typer: &Typer, t: TNodeId) -> Option<Span> {
        let tpd = &typer.tpd;
        let file = typer.file_of(tpd.span(t));
        let is_own = |at: Span| at.exists() && !at.is_in_other_source() && typer.file_of(at) == file;
        let mut todo = vec![(t, tpd.span(t))];
        while let Some((t, around)) = todo.pop() {
            let at = Some(tpd.span(t)).filter(|&at| is_own(at)).unwrap_or(around);
            let by_symbol = tpd.sym(t).is_some_and(|s| self.is_read(typer.u, s));
            if by_symbol || tpd.get(t).tpe.is_some_and(|tpe| self.mentions(typer.u, tpe)) {
                return Some(at);
            }
            todo.extend(tpd.children(t).iter().map(|&c| (c, at)));
        }
        None
    }

    /// Determines whether `s` or one of its owners is one of the definitions.
    fn is_read(&self, u: &Universe, s: SymbolId) -> bool {
        std::iter::successors(Some(s), |&s| u.symbol(s).owner).any(|s| self.definitions.contains(&s))
    }

    /// Determines whether type `t` mentions one of the definitions or a member of one.
    fn mentions(&mut self, u: &Universe, t: TypeId) -> bool {
        if let Some(&known) = self.mentions.get(&t) {
            return known;
        }
        let found =
            u.any_part(t, &mut |u, part| matches!(*u.ty(part), Type::Sym(_, s) if self.is_read(u, s)));
        self.mentions.insert(t, found);
        found
    }
}

/// Collects the classes, objects, values, methods and types defined in tree `t`.
fn definitions_in(typer: &Typer, t: TNodeId) -> Vec<SymbolId> {
    let tpd = &typer.tpd;
    let mut definitions = Vec::new();
    let mut todo = vec![t];
    while let Some(t) = todo.pop() {
        if matches!(tpd.tree(t), Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. }) {
            definitions.extend(tpd.sym(t));
        }
        todo.extend(tpd.children(t).iter());
    }
    definitions
}
