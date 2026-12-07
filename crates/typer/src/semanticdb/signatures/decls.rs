use names::nme;
use tasty::tags::{FIELDaccessor, PARAMsetter};
use tasty::{Kind, SymbolId, Universe};

/// The suffix of the names of setters.
const SETTER_SUFFIX: &str = "_=";

/// Lists the declarations of class `class` as dotty's scope does: without the local dummy, the
/// primary constructor after the type parameters, parameter accessors and their setters.
pub fn class_decls(u: &Universe, class: SymbolId) -> Vec<SymbolId> {
    let mut decls: Vec<SymbolId> = u
        .symbol(class)
        .decls
        .iter()
        .copied()
        .filter(|&d| !u.symbol(d).name.starts_with(nme::LOCAL_DUMMY_PREFIX))
        .collect();
    let Some(at) = decls.iter().position(|&d| u.symbol(d).name == nme::CONSTRUCTOR) else { return decls };
    let primary = decls.remove(at);
    let before = decls.iter().position(|&d| !is_param_part(u, &decls, d)).unwrap_or(decls.len());
    decls.insert(before, primary);
    decls
}

/// Determines whether `d` is a type parameter, a parameter accessor or the synthetic setter of one
/// among `decls`.
fn is_param_part(u: &Universe, decls: &[SymbolId], d: SymbolId) -> bool {
    let s = u.symbol(d);
    if s.kind == Kind::TypeParam || s.flags.has(PARAMsetter) {
        return true;
    }
    let Some(getter) = s.name.strip_suffix(SETTER_SUFFIX).filter(|_| s.flags.has(FIELDaccessor)) else {
        return false;
    };
    decls.iter().any(|&g| u.symbol(g).name == getter && u.symbol(g).flags.has(PARAMsetter))
}
