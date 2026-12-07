// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ExtractSemanticDB.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala

use super::Extractor;
use crate::Typer;
use crate::semanticdb::infos::{InfoContext, SymbolInformation, SymbolKinds};
use crate::tpd::{TNodeId, Tree};
use names::nme;
use rustc_hash::FxHashMap;
use tasty::tags::{FIELDaccessor, MUTABLE, PARAMsetter, PRIVATE, SYNTHETIC};
use tasty::{Kind, SymbolId};

/// The last characters of the names of global symbols (dotty's `isGlobalTerminal`).
const GLOBAL_TERMINALS: [char; 5] = ['/', '#', '.', ']', ')'];

/// The suffix of the names of setters.
const SETTER_SUFFIX: &str = "_=";

impl Extractor<'_> {
    /// Names `sym`, whose definition starts at offset `start` if known, and records its
    /// information unless it is a local symbol of a name recorded before (dotty's
    /// `registerSymbol`).
    pub fn register_symbol(&mut self, sym: SymbolId, kinds: SymbolKinds, start: Option<u32>) {
        let symbol = self.symbols.name(self.u, sym, start);
        let local = !symbol.is_empty() && !symbol.ends_with(GLOBAL_TERMINALS);
        if local && !self.local_infos.insert(symbol.clone()) {
            return;
        }
        let primary = self.primaries.contains(&sym);
        let overridden = self.overridden.get(&sym).cloned().unwrap_or_default();
        let cx = InfoContext { kinds, primary, overridden };
        let info = SymbolInformation::of(self.u, &mut self.symbols, sym, symbol, cx);
        self.infos.push(info);
    }

    /// Determines what definition `t` of `sym` tells of it beyond its flags: `val` or `var` for
    /// a value that is not a parameter, abstract for one without right-hand side that is no
    /// parameter, setter for a setter, abstract for a method without body, `val` or type for a
    /// pattern variable; nothing for a self (dotty's `symbolKinds`).
    pub fn symbol_kinds(&self, t: TNodeId, sym: SymbolId) -> SymbolKinds {
        if self.symbols.is_self(sym) {
            return SymbolKinds::default();
        }
        let s = self.u.symbol(sym);
        let class_owner = s.owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Class);
        let mut bits = 0;
        match *self.tpd.tree(t) {
            Tree::ValDef { rhs, .. } => {
                if s.kind != Kind::Param || class_owner {
                    bits |= if s.flags.has(MUTABLE) { SymbolKinds::VAR } else { SymbolKinds::VAL };
                }
                let param_accessor = s.flags.has(PARAMsetter);
                if rhs.is_none() && s.kind != Kind::Param && !s.is_case_accessor() && !param_accessor {
                    bits |= SymbolKinds::ABSTRACT;
                }
            }
            Tree::DefDef { paramss, rhs, .. } => {
                let clauses = self.tpd.clause_items(paramss);
                let single = clauses.len() == 1 && self.tpd.items(clauses[0]).len() == 1;
                let accessor = s.flags.has(FIELDaccessor) || s.flags.has(SYNTHETIC);
                if s.name.ends_with(SETTER_SUFFIX) && accessor && single {
                    bits |= SymbolKinds::SETTER;
                } else if rhs.is_none() {
                    bits |= SymbolKinds::ABSTRACT;
                }
            }
            Tree::Bind { .. } if s.kind.is_type() => bits |= SymbolKinds::TYPE_VAL,
            Tree::Bind { .. } => bits |= SymbolKinds::VAL,
            _ => {}
        }
        SymbolKinds(bits)
    }
}

/// Finds the members that each member defined in typed source file `file` overrides: none for a
/// constructor, a private member or one outside a class (dotty's `allOverriddenSymbols`).
pub fn overridden_members(typer: &mut Typer, file: TNodeId) -> FxHashMap<SymbolId, Vec<SymbolId>> {
    let mut defined = Vec::new();
    let mut todo = vec![file];
    while let Some(t) = todo.pop() {
        if matches!(typer.tpd.tree(t), Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. })
            && let Some(sym) = typer.tpd.sym(t)
        {
            defined.push(sym);
        }
        todo.extend(typer.tpd.children(t));
    }
    let mut out = FxHashMap::default();
    for sym in defined {
        let s = typer.u.symbol(sym);
        let in_class = s.owner.is_some_and(|o| typer.u.symbol(o).kind == Kind::Class);
        if !in_class || s.name == nme::CONSTRUCTOR || s.flags.has(PRIVATE) {
            continue;
        }
        let overridden = typer.overridden(sym);
        if !overridden.is_empty() {
            out.insert(sym, overridden);
        }
    }
    out
}
