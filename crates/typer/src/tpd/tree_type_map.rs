// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeTypeMap.scala

use rustc_hash::FxHashMap;
use tasty::{SymbolId, TypeId};

/// The substitutions of a tree copy: symbols, references, owners (dotty's `TreeTypeMap`).
#[derive(Clone, Default)]
pub struct TreeTypeMap {
    /// The references replaced, by the symbol referred to, with the types replacing them.
    pub refs: FxHashMap<SymbolId, TypeId>,
    /// The local definitions copied, from old symbol to new.
    pub syms: FxHashMap<SymbolId, SymbolId>,
    /// The owner whose definitions get `new_owner` as owner when copied.
    pub old_owner: Option<SymbolId>,
    pub new_owner: Option<SymbolId>,
    /// The classes whose `this` is replaced, with the types replacing them.
    pub this: Vec<(SymbolId, TypeId)>,
    /// Whether references to static members through static prefixes are kept.
    pub stop_at_static: bool,
    /// Whether classes are among the local definitions copied.
    pub classes: bool,
}
