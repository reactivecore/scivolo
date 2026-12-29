// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ContextFunctionResults.scala
//! How many context closures of a method's right-hand side its class file has as parameters.

use super::{SymbolId, Universe};
use crate::defn::CONTEXT_RESULT_COUNT;

impl Universe {
    /// Records that the right-hand side of method `m`, defined outside TASTy with a context
    /// function result, nests `count` context closures.
    pub fn record_context_result_count(&mut self, m: SymbolId, count: usize) {
        self.outside.context_result_counts.insert(m, count);
    }

    /// Determines how many context functions of the result of method `m` are parameter clauses in
    /// its class file (dotty's `contextResultCount`): two for `def m: A ?=> B ?=> C = x`, as its
    /// `@ContextResultCount` says in TASTy, none for an abstract one; `None` if it is defined
    /// outside TASTy and was not recorded.
    pub fn context_result_count(&mut self, m: SymbolId) -> Option<usize> {
        match self.symbol(m).tree.is_some() {
            true => {
                let count = self.annotation_int(m, CONTEXT_RESULT_COUNT);
                Some(count.and_then(|c| usize::try_from(c).ok()).unwrap_or(0))
            }
            false => self.outside.context_result_counts.get(&m).copied(),
        }
    }
}
