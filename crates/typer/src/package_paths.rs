// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//! The types of paths through packages as dotty's quotes see them, with each package a reference
//! through the path before it.

use crate::tpd::{TNodeId, Tpd, Tree as T};
use tasty::{Type, TypeId, Universe};

/// Rebuilds the type of path `t` with each package it selects on a package other than the root,
/// or on a path recorded for its qualifier, as a reference through the qualifier (dotty's
/// `selectionType`, `qualType.select`):
/// - the prefix of `scala.concurrent.duration.Duration` as
///   `TermRef(TermRef(TermRef(<root>.this, scala), concurrent), duration)`, not as
///   `TermRef(concurrent.this, duration)`;
/// - a package object selected on that path, as `scala.math.package` in `scala.math.package.Pi`,
///   and a member of a package or package object through it;
/// - an identifier through the path recorded for it, as `duration` imported from
///   `scala.concurrent`.
///
/// `None` for a tree whose type has no such package.
pub fn package_path_type(u: &mut Universe, tpd: &Tpd, t: TNodeId) -> Option<TypeId> {
    let &T::Select { qualifier, .. } = tpd.tree(t) else { return tpd.path_type(t) };
    let (tpe, qual_tpe) = (tpd.get(t).tpe?, tpd.get(qualifier).tpe?);
    let path = package_path_type(u, tpd, qualifier);

    let root = u.root();
    let package = match *u.ty(qual_tpe) {
        Type::Package(q) => Some(q),
        _ => None,
    };
    match *u.ty(tpe) {
        Type::Package(p) if path.is_some() || package.is_some_and(|q| q != root) => {
            let name = u.symbol(p).name.clone();
            let name = u.intern_name(&name);
            Some(u.intern_type(Type::TermRef(path.unwrap_or(qual_tpe), name)))
        }
        Type::Sym(Some(prefix), s) if prefix == qual_tpe => Some(u.intern_type(Type::Sym(Some(path?), s))),
        Type::Sym(None, s) if package.is_some() && u.symbol(s).owner == package => {
            Some(u.intern_type(Type::Sym(Some(path?), s)))
        }
        _ => None,
    }
}
