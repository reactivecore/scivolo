//! The TASTy file of each tree in a macro's arguments that inlining took from a library's method.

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
    One(FileId),
    /// Code of several files, or of one not known.
    Unknown,
}

impl Within {
    /// The files around the expansion of a call of a method of `file`, itself in `self`.
    fn and(self, file: Within) -> Within {
        match self {
            Within::Own => file,
            _ if self == file => self,
            _ => Within::Unknown,
        }
    }
}

impl Host {
    /// Notes the TASTy file of the trees of macro argument `root` with a span in another source: of
    /// the inline methods whose expansions they are in, if all are of one file. A tree in the
    /// result of a macro, which the macro's quotes of another file may hold, gets none, as does one
    /// in code of another source that no such expansion holds (`typeChecks` code), and one that
    /// several trees share (an inline argument, in the call and in its binding) in code of several
    /// files.
    pub fn note_inlined(&mut self, root: TNodeId) {
        let mut found: FxHashMap<TNodeId, Within> = FxHashMap::default();
        let mut todo = vec![(root, Within::Own)];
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

        for (t, within) in found {
            if let Within::One(file) = within
                && self.is_from_other_source(t)
            {
                self.made.inlined_files.insert(t, file);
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
