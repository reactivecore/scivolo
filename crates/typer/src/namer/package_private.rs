// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! The access qualifiers of new definitions: `private` at package level and `private[C]`.

use crate::typer::Typer;
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Records the access qualifier of new definition `sym`: its package if it is `private` at
    /// package level (`package_private`), else the class `within` its `private[C]` names.
    pub fn record_access_qualifier(
        &mut self,
        sym: SymbolId,
        package_private: bool,
        within: Option<SymbolId>,
    ) {
        if package_private {
            let owner = self.u.symbol(sym).owner;
            let package = match owner {
                Some(o) if self.u.symbol(o).kind == Kind::Package => Some(o),
                o => o.and_then(|o| self.u.symbol(o).owner),
            };
            self.syms.private_within.extend(package.map(|p| (sym, p)));
        }
        self.syms.private_within.extend(within.map(|c| (sym, c)));
        self.u.set_access_qualifier(sym, self.syms.private_within.get(&sym).copied());
    }

    /// Whether `owner` is a package or a package object, whose private members are private to the
    /// package (dotty's `skipWeakOwner`).
    pub fn is_package_level(&self, owner: SymbolId) -> bool {
        self.u.symbol(owner).kind == Kind::Package || self.is_named_package_object(owner)
    }
}
