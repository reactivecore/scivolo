// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Code typed while implicit searches are open: the code of a `typeChecks` that a candidate's
//! expansion checks, and definitions completed inside a search.

use super::super::Typer;
use super::history::{History, Lazy};
use crate::tpd::{TNodeId, Tree};
use names::name_kinds::LAZY_IMPLICIT;

/// What the history held before the code of a `typeChecks` was typed.
pub struct AroundChecked {
    around_checked: usize,
    lazies: Vec<Lazy>,
}

impl History {
    /// Tells whether no search is open in the code being typed; one around the code of a
    /// `typeChecks`, whose candidate's expansion checks that code, does not count.
    pub fn is_outermost(&self) -> bool {
        self.open.len() == self.around_checked
    }

    /// Starts the code of a `typeChecks`: the searches open around it stay open for the divergence
    /// check only, as dotty's context of that code keeps their history.
    pub fn enter_checked_code(&mut self) -> AroundChecked {
        AroundChecked {
            around_checked: std::mem::replace(&mut self.around_checked, self.open.len()),
            lazies: std::mem::take(&mut self.lazies),
        }
    }

    /// Ends the code of a `typeChecks` that `enter_checked_code` started.
    pub fn leave_checked_code(&mut self, around: AroundChecked) {
        self.around_checked = around.around_checked;
        self.lazies = around.lazies;
    }
}

impl Typer<'_> {
    /// Adds the references to by-name implicits in `tree`, the expansion of an inline candidate that
    /// copied them, to those the dictionary replaces, as in `inline given w: (next: => W) => W`.
    pub fn link_copied_refs(&mut self, tree: TNodeId) {
        if self.history.lazies.is_empty() {
            return;
        }
        for t in self.tpd.subtrees(tree) {
            let Tree::Ident { name } = *self.tpd.tree(t) else { continue };
            if self.tpd.sym(t).is_some() {
                continue;
            }
            let Some(number) = self.names.text(name.name).strip_prefix(LAZY_IMPLICIT) else { continue };
            let lazy = self.history.lazies.iter_mut().find(|l| number.parse() == Ok(l.number));
            if let Some(lazy) = lazy.filter(|l| !l.refs.contains(&t)) {
                lazy.refs.push(t);
            }
        }
    }

    /// Runs `f` without the open implicit searches, for a definition completed inside them.
    pub fn outside_searches<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let open = std::mem::take(&mut self.history.open);
        let around_checked = std::mem::replace(&mut self.history.around_checked, 0);
        let result = f(self);
        self.history.open = open;
        self.history.around_checked = around_checked;
        result
    }
}
