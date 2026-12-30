//! Symbols by their kind and name, as dotty's messages show them.

use tasty::tags::{LAZY, MUTABLE};
use tasty::{Kind, SymbolId, Universe};

/// Shows class or member `s` by kind and name: `trait T`, `object O`, `method f`, `lazy value v`.
pub fn described(u: &Universe, s: SymbolId) -> String {
    let symbol = u.symbol(s);
    if let Some(name) = tasty::module_name(&symbol.name).filter(|_| u.is_module_class(s)) {
        return format!("object {name}");
    }
    let kind = match symbol.kind {
        Kind::Class if u.is_trait(s) => "trait",
        Kind::Class => "class",
        Kind::Def => "method",
        _ if symbol.flags.has(LAZY) => "lazy value",
        _ if symbol.flags.has(MUTABLE) => "variable",
        _ => "value",
    };
    format!("{kind} {}", symbol.name)
}
