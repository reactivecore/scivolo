// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ExtractSemanticDB.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala

use super::Extractor;
use crate::Typer;
use crate::semanticdb::infos::{InfoContext, SymbolInformation, SymbolKinds, TypedParts};
use crate::semanticdb::is_global;
use crate::semanticdb::types::SemanticTypes;
use crate::tpd::{TNodeId, Tree};
use names::nme;
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::tags::{FIELDaccessor, MUTABLE, PARAMsetter, PRIVATE, SYNTHETIC};
use tasty::{Kind, SymbolId};

/// The last characters of the names of global symbols (dotty's `isGlobalTerminal`).
const GLOBAL_TERMINALS: [char; 5] = ['/', '#', '.', ']', ')'];

/// The suffix of the names of setters.
const SETTER_SUFFIX: &str = "_=";

/// The symbol informations of a document so far.
pub struct Registered {
    pub infos: Vec<SymbolInformation>,
    /// The names of the local symbols whose informations are recorded.
    locals: FxHashSet<String>,
    /// The primary constructors of the templates traversed.
    pub primaries: FxHashSet<SymbolId>,
    /// The members each member defined in the source file overrides.
    pub overridden: FxHashMap<SymbolId, Vec<SymbolId>>,
}

impl Registered {
    /// Starts the informations of typed source file `file`, finding the members its members
    /// override.
    pub fn new(typer: &mut Typer, file: TNodeId) -> Registered {
        let overridden = overridden_members(typer, file);
        Registered {
            infos: Vec::new(),
            locals: FxHashSet::default(),
            primaries: FxHashSet::default(),
            overridden,
        }
    }
}

impl Extractor<'_> {
    /// Names `sym`, whose definition starts at offset `start` if known, and records its
    /// information unless it is a local symbol of a name recorded before (dotty's
    /// `registerSymbol`).
    pub fn register_symbol(&mut self, sym: SymbolId, kinds: SymbolKinds, start: Option<u32>) {
        let symbol = self.symbols.name(self.u, sym, start);
        let local = !symbol.is_empty() && !symbol.ends_with(GLOBAL_TERMINALS);
        if local && !self.registered.locals.insert(symbol.clone()) {
            return;
        }
        self.name_scopes(sym);
        let typed = self.typed_parts(sym);
        let primary = self.registered.primaries.contains(&sym);
        let overridden = self.registered.overridden.get(&sym).cloned().unwrap_or_default();
        let cx = InfoContext { kinds, primary, overridden, typed };
        let info = SymbolInformation::of(self.u, &mut self.symbols, sym, symbol, cx);
        self.registered.infos.push(info);
    }

    /// Names the local symbols the scopes of the signature of `sym` list: of a class its type
    /// parameters and declarations, of a method its type and term parameters, in their order
    /// (dotty's `toSemanticSig` as far as it names symbols without types).
    fn name_scopes(&mut self, sym: SymbolId) {
        let kind = self.u.symbol(sym).kind;
        if !matches!(kind, Kind::Class | Kind::Def) {
            return;
        }
        let decls = self.u.symbol(sym).decls.clone();
        let (type_params, others): (Vec<_>, Vec<_>) =
            decls.into_iter().partition(|&d| self.u.symbol(d).kind == Kind::TypeParam);
        let params =
            others.into_iter().filter(|&d| kind == Kind::Class || self.u.symbol(d).kind == Kind::Param);
        for d in type_params.into_iter().chain(params.collect::<Vec<_>>()) {
            if !is_global(self.u, d) {
                self.symbols.name(self.u, d, None);
            }
        }
    }

    /// Translates the signature and annotations of `sym`: the annotations written on it, the
    /// last first, as dotty prepends each to the symbol's.
    fn typed_parts(&mut self, sym: SymbolId) -> TypedParts {
        let annots = self.tpd.annotations(sym).iter().rev().filter(|&&a| !self.tpd.is_internal_annotation(a));
        let annots: Vec<_> = annots.map(|&a| self.tpd.tpe(a)).collect();
        let mut types = SemanticTypes::new(self.u, &mut self.symbols, &mut self.scopes, sym);
        TypedParts::of(&mut types, sym, &annots)
    }

    /// Records the informations of the fake symbols registered, after those of the document's
    /// symbols (dotty's `fakeSymbols`, appended in `ExtractSemanticDB`).
    pub fn register_fake_symbols(&mut self) {
        let root = self.u.root();
        let mut types = SemanticTypes::new(self.u, &mut self.symbols, &mut self.scopes, root);
        let fakes = types.registered_fake_infos();
        self.registered.infos.extend(fakes);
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
fn overridden_members(typer: &mut Typer, file: TNodeId) -> FxHashMap<SymbolId, Vec<SymbolId>> {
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
