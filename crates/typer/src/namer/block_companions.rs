// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! The companions of the classes a block defines, found in the block's own scope.

use tasty::{SymbolId, Universe, module_class_name};

/// Pairs each class among the symbols `scoped` of one block with the object of its name and
/// that object's class among them, as `case class Group(v: Int)` with its companion, so that a
/// later block of the same method defining another `Group` keeps its own (dotty's
/// `companionNamed` in the context's scope).
pub fn pair(u: &mut Universe, scoped: &[SymbolId]) {
    let named = |u: &Universe, name: &str, is: fn(&Universe, SymbolId) -> bool| {
        scoped.iter().copied().find(|&s| u.symbol(s).name == name && is(u, s))
    };
    for &class in scoped {
        if !u.is_class(class) || u.is_module_class(class) {
            continue;
        }
        let name = u.symbol(class).name.clone();
        let Some(module) = named(u, &name, Universe::is_module) else { continue };
        let Some(module_class) = named(u, &module_class_name(&name), Universe::is_module_class) else {
            continue;
        };
        u.pair_block_companions(class, module, module_class);
    }
}
