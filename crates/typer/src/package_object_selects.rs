// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//! Selections on a package of members of its package object, through the object.

use crate::Typer;
use crate::tpd::{TNodeId, Tpd, Tree as T};
use syntax::ast::TName;
use tasty::{SymbolId, Type, Universe};

/// Determines the package object that term selection `id` on a package selects its member from
/// (dotty's `packageObjFor`): `scala.math.package` for `scala.math.Pi`; `None` for a selection
/// of a package's own member or one on another qualifier.
pub fn package_object(u: &Universe, tpd: &Tpd, id: TNodeId) -> Option<SymbolId> {
    let &T::Select { qualifier, name } = tpd.tree(id) else { return None };
    let types = u.types();
    if name.is_type || !matches!(*types.get(tpd.get(qualifier).tpe?), Type::Package(_)) {
        return None;
    }
    let Type::Sym(Some(prefix), _) = *types.get(tpd.get(id).tpe?) else { return None };
    match *types.get(prefix) {
        Type::Sym(None, m) if u.is_module(m) => Some(m),
        _ => None,
    }
}

impl Typer<'_> {
    /// Rewrites each selection `p.x` under `root` of a member `x` of a package object of package
    /// `p` to `p.package.x` (dotty's `PostTyper.transformSelect`); the new qualifier has the span
    /// of `p`.
    pub fn select_package_objects(&mut self, root: TNodeId) {
        let mut found = Vec::new();
        self.tpd.fold((), root, &mut |(), t| {
            if let Some(m) = package_object(self.u, &self.tpd, t) {
                found.push((t, m));
            }
        });

        for (t, m) in found {
            let T::Select { qualifier, name } = *self.tpd.tree(t) else { continue };
            let Some(Type::Sym(prefix, _)) = self.tpd.get(t).tpe.map(|tpe| *self.u.ty(tpe)) else { continue };
            let object = TName { name: self.names.intern(&self.u.symbol(m).name), is_type: false };
            let span = self.tpd.span(qualifier);
            let qualifier = self.tpd.node(T::Select { qualifier, name: object }, span, prefix, Some(m));
            self.tpd.get_mut(t).tree = T::Select { qualifier, name };
        }
    }
}
