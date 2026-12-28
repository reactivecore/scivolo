//! Of which symbols `Symbol.flags` gives all of dotty's flags, so that `Flags.show` may show them.

use super::Fallible;
use crate::host::Host;
use tasty::tags::{MUTABLE, OBJECT};
use tasty::{Kind, SymbolId};

impl Host {
    /// Determines whether `flags` gives all of dotty's flags of `s`: those of a method or constructor
    /// of a Java class, those of a class read from the class path's TASTy, and those
    /// of a value, parameter or method but a constructor of Scala 3 code, from TASTy or source.
    /// Not known is the `StableRealizable` of a value or parameter where trees that may use it as
    /// a path go untyped: those of an earlier run of the suspended files for its definitions, any
    /// other file's bodies under `--file-group`.
    /// Only `Symbol.flags` asks, so it refuses as `completed` does.
    pub fn flags_known(&mut self, s: SymbolId) -> Fallible<bool> {
        self.completed(s)?;
        let sym = self.u.symbol(s);
        let (kind, owner) = (sym.kind, sym.owner);
        let java_class = |o: SymbolId| self.u.is_from_classfile(o) && !self.u.symbol(o).flags.has(OBJECT);
        if kind == Kind::Def && owner.is_some_and(java_class) {
            return Ok(true);
        }
        if self.u.is_constructor(s) {
            return Ok(owner.is_some_and(|o| self.is_java_class(o)));
        }
        if kind == Kind::Class {
            return Ok(self.is_class_path_tasty(s));
        }
        let scala2_pickle = |o: SymbolId| self.u.is_scala2(o) && self.u.symbol(o).tree.is_none();
        Ok(kind.is_term()
            && !self.u.is_java_defined(s)
            && !owner.is_some_and(scala2_pickle)
            && !self.may_be_used_as_path_unseen(s))
    }

    /// Determines whether trees the run does not type may use value or parameter `s` as a path,
    /// so that its `StableRealizable` is not known: under `--file-group`, only a member another
    /// file can name.
    fn may_be_used_as_path_unseen(&self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        let value =
            matches!(sym.kind, Kind::Val | Kind::Param) && !sym.flags.has(OBJECT) && !sym.flags.has(MUTABLE);
        let partial = self.u.paths_partial() && !self.is_local(s);
        value && !self.u.is_used_as_path(s) && (partial || self.in_earlier_run(s))
    }

    /// Determines whether `s` is local: a term owns it or one of its owners.
    fn is_local(&self, s: SymbolId) -> bool {
        let mut owner = self.u.symbol(s).owner;
        while let Some(o) = owner {
            if self.u.symbol(o).kind.is_term() {
                return true;
            }
            owner = self.u.symbol(o).owner;
        }
        false
    }
}
