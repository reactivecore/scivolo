// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala
//   compiler/src/dotty/tools/dotc/semanticdb/generated/SymbolInformation.scala

use super::SymbolKinds;
use tasty::tags::{
    ABSTRACT, CASE, CONTRAVARIANT, COVARIANT, ENUM, FINAL, GIVEN, IMPLICIT, INFIX, INLINE, LAZY, OBJECT,
    OPAQUE, OPEN, SEALED, STATIC, TRANSPARENT,
};
use tasty::{SymbolId, Universe};

/// The bits of `SymbolInformation.Property` set by a modifier tag, in dotty's order.
const PROPERTY_TAGS: [(u8, i32); 9] = [
    (SEALED, 16),
    (COVARIANT, 256),
    (CONTRAVARIANT, 512),
    (STATIC, 4096),
    (ENUM, 16384),
    (GIVEN, 65536),
    (INLINE, 131072),
    (OPEN, 262144),
    (TRANSPARENT, 524288),
];

/// The other bits of `SymbolInformation.Property`.
mod property {
    pub const ABSTRACT: i32 = 4;
    pub const FINAL: i32 = 8;
    pub const IMPLICIT: i32 = 32;
    pub const LAZY: i32 = 64;
    pub const CASE: i32 = 128;
    pub const VAL: i32 = 1024;
    pub const VAR: i32 = 2048;
    pub const PRIMARY: i32 = 8192;
    pub const INFIX: i32 = 1048576;
    pub const OPAQUE: i32 = 2097152;
}

/// Determines the `SymbolInformation.Property` bits of `sym` with `kinds`, `primary` if it is a
/// primary constructor; of an object's class those of the object: abstract for an abstract class
/// or a member without right-hand side, final also for an object, `implicit` also for a `given`,
/// `lazy` but not for an object, case for a case class or object or an enum case, `val` and `var`
/// by the definition, and those of the modifiers (dotty's `symbolProps`).
pub fn properties(u: &mut Universe, sym: SymbolId, kinds: SymbolKinds, primary: bool) -> i32 {
    if u.is_module_class(sym)
        && let Some(module) = u.source_module(sym)
    {
        return properties(u, module, kinds, primary);
    }
    let s = u.symbol(sym);
    let (flags, is_type) = (s.flags, s.kind.is_type());
    let module = flags.has(OBJECT);
    let mut props = 0;
    let mut set = |on: bool, bit: i32| props |= if on { bit } else { 0 };
    set(primary, property::PRIMARY);
    set(is_type && flags.has(ABSTRACT) || kinds.has(SymbolKinds::ABSTRACT), property::ABSTRACT);
    set(flags.has(FINAL) || module && !is_type, property::FINAL);
    set(flags.has(IMPLICIT) || flags.has(GIVEN), property::IMPLICIT);
    set(flags.has(LAZY) && !module, property::LAZY);
    let case = module || is_type && !kinds.has(SymbolKinds::TYPE_VAL) || flags.has(ENUM);
    set(flags.has(CASE) && case, property::CASE);
    set(kinds.has(SymbolKinds::VAL), property::VAL);
    set(kinds.has(SymbolKinds::VAR) || kinds.has(SymbolKinds::SETTER), property::VAR);
    for (tag, bit) in PROPERTY_TAGS {
        set(flags.has(tag), bit);
    }
    set(flags.has(INFIX), property::INFIX);
    set(flags.has(OPAQUE), property::OPAQUE);
    props
}
