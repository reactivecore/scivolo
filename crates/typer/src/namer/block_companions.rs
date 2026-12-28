// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! The companions of the classes a block defines, found in the block's own scope.

use tasty::{SymbolId, Universe, module_class_name, module_name};

/// Pairs each class among the symbols `scoped` of one block with the object of its name and
/// that object's class among them, as `case class Group(v: Int)` with its companion, and marks a
/// class or object without one, so that another block of the same method or class defining
/// another `Group` keeps its own (dotty's `companionNamed` in the context's scope).
pub fn pair(u: &mut Universe, scoped: &[SymbolId]) {
    let named = |u: &Universe, name: &str, is: fn(&Universe, SymbolId) -> bool| {
        scoped.iter().copied().find(|&s| u.symbol(s).name == name && is(u, s))
    };
    for &class in scoped {
        if !u.is_class(class) {
            continue;
        }
        let name = u.symbol(class).name.clone();
        if u.is_module_class(class) {
            let is_plain_class = |u: &Universe, s| u.is_class(s) && !u.is_module_class(s);
            if module_name(&name).is_none_or(|n| named(u, n, is_plain_class).is_none()) {
                u.mark_alone_in_block(class);
            }
            continue;
        }

        let module = named(u, &name, Universe::is_module);
        let module_class = named(u, &module_class_name(&name), Universe::is_module_class);
        match (module, module_class) {
            (Some(module), Some(module_class)) => u.pair_block_companions(class, module, module_class),
            _ => u.mark_alone_in_block(class),
        }
    }
}

/// Pairs the copies among `copies`, the definitions of one block each with its copy, as the
/// definitions are; marks the others as without a companion, those read from TASTy among them, as
/// dotty finds no companion in a block it unpickled: with `class A; object A { given Show[A] }`
/// in an inline method of a library, `summonInline[Show[A]]` in its expansion finds nothing.
pub fn pair_copies(u: &mut Universe, copies: &[(SymbolId, SymbolId)]) {
    let copy_of = |s: SymbolId| copies.iter().find(|c| c.0 == s).map(|c| c.1);
    for &(original, copy) in copies {
        if !u.is_class(copy) || original == copy {
            continue;
        }
        let companion = u.block_companion(original);
        let Some(companion_copy) = companion.and_then(copy_of) else {
            u.mark_alone_in_block(copy);
            continue;
        };
        let module_class = copies.iter().find(|&&(s, _)| u.block_companion(s) == Some(original));
        if let (false, Some(&(_, module_class))) = (u.is_module_class(copy), module_class) {
            u.pair_block_companions(copy, companion_copy, module_class);
        }
    }
}
