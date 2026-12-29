use super::SymbolId;
use crate::shared_map::{SharedMap, SharedSet};
use crate::types::{Binder, TypeId};

/// Holds the facts of the symbols and type lambdas defined outside TASTy that TASTy would carry.
#[derive(Clone, Default)]
pub struct OutsideFacts {
    /// The abstract methods and values among the symbols defined outside TASTy.
    pub deferred: SharedSet<SymbolId>,
    /// The classes defined outside TASTy that have initialization code.
    pub with_inits: SharedSet<SymbolId>,
    /// How many context closures the right-hand side of each method with a context function result
    /// nests.
    pub context_result_counts: SharedMap<SymbolId, usize>,
    /// The parameter symbols of the methods of Java sources asked for.
    pub java_source_params: SharedMap<SymbolId, Vec<SymbolId>>,
    /// The classes defined outside TASTy in a unit that behaves as the Scala 2 library.
    pub scala2_classes: SharedSet<SymbolId>,
    /// The bridges to methods of Java or Scala 2 classes and the forwarders to Java methods, erased
    /// as those, by their language.
    pub bridge_languages: SharedMap<SymbolId, super::SourceLanguage>,
    /// The right-hand sides of the opaque types defined outside TASTy.
    pub opaque_aliases: SharedMap<SymbolId, TypeId>,
    /// The offsets at which the sources being typed define their symbols.
    pub definition_points: SharedMap<SymbolId, u32>,
    /// The declared variances of the type lambdas made outside TASTy that declare them.
    pub lambda_variances: SharedMap<Binder, Vec<i8>>,
    /// The type lambdas made outside TASTy whose variances are structural.
    pub structural_lambdas: SharedSet<Binder>,
}
