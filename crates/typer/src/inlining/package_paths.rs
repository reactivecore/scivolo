// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala

use super::Inlining;
use crate::tpd::{TNodeId, Tree as T};
use tasty::{Type, TypeId};

impl Inlining<'_> {
    /// Rebuilds the type of path `t` with each package it selects on a package other than the
    /// root as a reference through the qualifier (dotty's `selectionType`, `qualType.select`):
    /// the prefix of `scala.concurrent.duration.Duration` as
    /// `TermRef(TermRef(TermRef(<root>.this, scala), concurrent), duration)`, not as
    /// `TermRef(concurrent.this, duration)`; a member of a package object through the object on
    /// that path. `None` for a tree whose type has no such package.
    pub fn package_path_type(&mut self, t: TNodeId) -> Option<TypeId> {
        let &T::Select { qualifier, .. } = self.tpd.tree(t) else { return None };
        let (tpe, qual_tpe) = (self.tpd.get(t).tpe?, self.tpd.get(qualifier).tpe?);
        let path = self.package_path_type(qualifier);

        let root = self.u.root();
        match *self.u.ty(tpe) {
            Type::Package(p) if matches!(*self.u.ty(qual_tpe), Type::Package(q) if q != root) => {
                let name = self.u.symbol(p).name.clone();
                let name = self.u.intern_name(&name);
                Some(self.u.intern_type(Type::TermRef(path.unwrap_or(qual_tpe), name)))
            }
            Type::Sym(Some(prefix), s) => {
                let path = path?;
                let package = |u: &tasty::Universe| match *u.ty(qual_tpe) {
                    Type::Package(q) => Some(q),
                    _ => None,
                };
                let prefix = match *self.u.ty(prefix) {
                    _ if prefix == qual_tpe => path,
                    Type::Sym(None, object) if self.u.symbol(object).owner == package(self.u) => {
                        self.u.intern_type(Type::Sym(Some(path), object))
                    }
                    _ => return None,
                };
                Some(self.u.intern_type(Type::Sym(Some(prefix), s)))
            }
            _ => None,
        }
    }
}
