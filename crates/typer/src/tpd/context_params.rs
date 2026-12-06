//! The unique numbers of context closure parameters named after their expected type's parameters.

use super::Tpd;
use tasty::SymbolId;

impl Tpd {
    /// Records `num`, the number of context closure parameter `param`, whose name is its
    /// expected type's parameter's (dotty's `ContextFunctionParamName` of that name).
    pub fn mark_context_param(&mut self, param: SymbolId, num: u32) {
        self.context_params.insert(param, num);
    }

    /// The number `mark_context_param` recorded for `param`.
    pub fn context_param(&self, param: SymbolId) -> Option<u32> {
        self.context_params.get(&param).copied()
    }
}
