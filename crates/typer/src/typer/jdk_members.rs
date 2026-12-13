//! Members of `Any` selected from JDK classes nativelib redefines.

use super::Typer;
use names::nme;
use tasty::SymbolId;

impl Typer<'_> {
    /// The member of `Any` the JDK's `java.lang.Class` inherits where nativelib's `_Class`
    /// overrides `sym` (`equals`, `hashCode`); `sym` otherwise.
    pub fn jdk_inherited(&mut self, sym: SymbolId) -> SymbolId {
        let s = self.u.symbol(sym);
        let name = s.name.clone();
        let Some(owner) = s.owner.filter(|_| matches!(name.as_str(), nme::EQUALS | nme::HASH_CODE)) else {
            return sym;
        };
        if self.u.full_name(owner) != "java.lang.Class" {
            return sym;
        }
        let any = self.u.defn().any;
        self.u.decls_named(any, &name).first().copied().unwrap_or(sym)
    }
}
