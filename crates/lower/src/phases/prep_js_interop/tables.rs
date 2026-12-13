use rustc_hash::FxHashMap;
use syntax::ast::Span;
use syntax::diag::Diagnostics;
use tasty::SymbolId;

/// What the Scala.js phases record of a unit for later phases and the backend.
#[derive(Default)]
pub struct JsTables {
    /// The JS class whose value each field `ExplicitJSClasses` made in a JS type holds.
    pub class_fields: FxHashMap<SymbolId, SymbolId>,
    /// The coordinate of the local of each local JS class's value, the span of the class's
    /// definition.
    pub class_local_coords: FxHashMap<SymbolId, Span>,
    /// The `js.Symbol` value each member's `@JSName` names.
    pub name_symbols: FxHashMap<SymbolId, SymbolId>,
    /// The string constant each member's `@JSName` names.
    pub name_strings: FxHashMap<SymbolId, String>,
    /// The diagnostics of the exports of the unit if its exporters were defined before pickling,
    /// which `PrepJSInterop` reports.
    pub export_diags: Option<Diagnostics>,
}
