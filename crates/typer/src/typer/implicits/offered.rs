//! The implicit members a class body or an import path offers, for the checks after typing.

use super::super::Typer;
use super::candidates::{implicit_members, this_implicit_members};
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// Lists the implicit members of `this` in the body of class `c`, its private ones included.
    pub fn implicits_of_this(&mut self, c: SymbolId) -> Vec<SymbolId> {
        this_implicit_members(self, c)
    }

    /// Lists the implicit members of the object, value or package of import path type `qual`, of a
    /// package those of its package objects.
    pub fn implicits_of_path(&mut self, qual: TypeId) -> Vec<SymbolId> {
        let Some(site) = self.import_site_class(qual) else { return Vec::new() };
        let classes = match self.u.symbol(site).is_package() {
            true => self.u.package_objects(site).unwrap_or_default(),
            false => vec![site],
        };
        classes.into_iter().flat_map(|c| implicit_members(self, c, true)).collect()
    }
}
