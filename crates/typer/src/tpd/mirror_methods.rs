//! The methods companion objects have that their mirror takes as its `fromProduct` or `ordinal`.

use super::Tpd;
use tasty::SymbolId;

impl Tpd {
    /// Records `existing`, the method of companion object class `module_class` its mirror takes
    /// as its own, or `None` where the mirror's method is synthesized.
    pub fn mark_mirror_method(&mut self, module_class: SymbolId, existing: Option<SymbolId>) {
        self.mirror_methods.insert(module_class, existing);
    }

    /// The decision `mark_mirror_method` recorded for `module_class`, `None` if there is none.
    pub fn mirror_method(&self, module_class: SymbolId) -> Option<Option<SymbolId>> {
        self.mirror_methods.get(&module_class).copied()
    }
}
