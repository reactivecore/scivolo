use super::SymbolId;
use crate::types::{Binder, TypeId};
use rustc_hash::{FxHashMap, FxHashSet};

/// Holds the facts of the symbols and type lambdas defined outside TASTy that TASTy would carry.
#[derive(Default)]
pub struct OutsideFacts {
    /// The abstract methods and values among the symbols defined outside TASTy.
    pub deferred: FxHashSet<SymbolId>,
    /// The classes defined outside TASTy that have initialization code.
    pub with_inits: FxHashSet<SymbolId>,
    /// How many context closures the right-hand side of each method with a context function result
    /// nests.
    pub context_result_counts: FxHashMap<SymbolId, usize>,
    /// The parameter symbols of the methods of Java sources asked for.
    pub java_source_params: FxHashMap<SymbolId, Vec<SymbolId>>,
    /// The classes defined outside TASTy in a unit that behaves as the Scala 2 library.
    pub scala2_classes: FxHashSet<SymbolId>,
    /// The bridges to methods of Java or Scala 2 classes and the forwarders to Java methods, erased
    /// as those, by their language.
    pub bridge_languages: FxHashMap<SymbolId, super::SourceLanguage>,
    /// The right-hand sides of the opaque types defined outside TASTy.
    pub opaque_aliases: FxHashMap<SymbolId, TypeId>,
    /// The offsets at which the sources being typed define their symbols.
    pub definition_points: FxHashMap<SymbolId, u32>,
    /// The declared variances of the type lambdas made outside TASTy that declare them.
    pub lambda_variances: FxHashMap<Binder, Vec<i8>>,
    /// The type lambdas made outside TASTy whose variances are structural.
    pub structural_lambdas: FxHashSet<Binder>,
}
