//! The source of each tree in a macro's arguments with a span in another source: the TASTy file of
//! the library's method inlining took it from, or the code of `typeChecks`.

use crate::host::Host;
use rustc_hash::FxHashMap;
use tasty::FileId;
use tasty::tags::MACRO;
use typer::tpd::{TNodeId, Tree as T};

/// The library files that the inline calls around a tree take code from.
#[derive(Clone, Copy, PartialEq)]
enum Within {
    /// The tree is in no code of a library.
    Own,
    /// The tree is written in the code of `typeChecks`.
    Checked,
    One(FileId),
    /// Code of several files, or of one not known.
    Unknown,
}

impl Within {
    /// The files around the expansion of a call of a method of `file`, itself in `self`; not known
    /// in the code of `typeChecks`, whose trees the expansion holds too.
    fn and(self, file: Within) -> Within {
        match self {
            Within::Own => file,
            Within::Checked if file == Within::Own => file,
            _ if self == file => self,
            _ => Within::Unknown,
        }
    }
}

impl Host {
    /// Notes the TASTy file of the trees of macro argument `root` with a span in another source: of
    /// the inline methods whose expansions they are in, if all are of one file. A tree in the
    /// result of a macro, which the macro's quotes of another file may hold, gets none, as does one
    /// in code of another source that no such expansion holds, and one that several
    /// trees share (an inline argument, in the call and in its binding) in code of several files.
    /// Notes as well the trees of a root written in the code of `typeChecks` that lie in no
    /// library expansion.
    pub fn note_inlined(&mut self, root: TNodeId) {
        let checked = self.typer.checked_code.is_some() && self.typer.checked_args.contains(&root);
        self.note_within(root, if checked { Within::Checked } else { Within::Own });
    }

    /// Notes the trees of `root`, an implicit argument the typer found, that lie in the code of
    /// `typeChecks` the macro call is in, as `note_inlined` does. Places them at the start of the
    /// expansion if that is a call in the file, whose inline method calls `typeChecks`.
    pub fn note_found(&mut self, root: TNodeId) {
        if self.typer.checked_code.is_none() {
            return;
        }
        self.note_within(root, Within::Checked);

        if !self.expansion.is_in_other_source() {
            let at = self.expansion.without_inlined_call().start_pos();
            for t in std::mem::take(&mut self.made.checked_trees) {
                self.tpd.get_mut(t).span = at;
            }
        }
    }

    fn note_within(&mut self, root: TNodeId, around: Within) {
        let mut found: FxHashMap<TNodeId, Within> = FxHashMap::default();
        let mut todo = vec![(root, around)];
        while let Some((t, mut within)) = todo.pop() {
            if within == Within::Own && self.is_from_other_source(t) {
                within = Within::Unknown;
            }
            match found.get(&t) {
                Some(&known) if known == within || known == Within::Unknown => continue,
                Some(_) => within = Within::Unknown,
                None => {}
            }
            found.insert(t, within);
            let inner = match *self.tpd.tree(t) {
                T::Inlined { call: Some(call), .. } => within.and(self.inlined_from(call)),
                _ => within,
            };
            todo.extend(self.tpd.children(t).iter().map(|&c| (c, inner)));
        }

        found.retain(|&t, _| self.is_from_other_source(t));
        for (t, within) in found {
            match within {
                Within::One(file) => {
                    self.made.inlined_files.insert(t, file);
                }
                Within::Checked => {
                    self.made.checked_trees.insert(t);
                }
                Within::Own | Within::Unknown => {}
            }
        }
    }

    /// Whether the span of `t` lies in another source than the calling unit's.
    fn is_from_other_source(&self, t: TNodeId) -> bool {
        self.tpd.span(t).without_inlined_call().is_in_other_source()
    }

    /// The file of the inline method inline call `call` calls, `Own` for one of a source of the run.
    fn inlined_from(&self, mut call: TNodeId) -> Within {
        while let T::Apply { fun, .. } | T::TypeApply { fun, .. } = *self.tpd.tree(call) {
            call = fun;
        }
        let Some(method) = self.tpd.sym(call).map(|s| self.u.symbol(s)) else { return Within::Unknown };
        match method.tree {
            _ if method.flags.has(MACRO) => Within::Unknown,
            Some((file, _)) => Within::One(file),
            None => Within::Own,
        }
    }
}
