//! The frontend's side of a running macro: the typer's trees and tables, lent for the run, and
//! the expressions and types the macro holds by number.

mod holes;
mod natives;
mod settings;
mod type_numbers;

use crate::Tables;
use crate::reflect::Fallible;
pub use settings::Settings;
use syntax::ast::Span;
use syntax::names::{FreshNames, Names};
use syntax::source::SourceFile;
use tasty::{SymbolId, TypeId, Universe};
use typer::Refusal;
use typer::inlining::{MacroRefusal, Quoted, Reports};
use typer::tpd::{TNodeId, Tpd};
use typer::unpickle::QuotePattern;

/// A term hole of a quote.
struct Hole {
    placeholder: TNodeId,
    index: u32,
    /// An expression `Ok`, a type `Err`.
    args: Vec<Result<u32, u32>>,
    filled: Option<u32>,
}

/// A quote unpickled for the macro: its tree, spliced types and term holes.
struct Unpickled {
    root: TNodeId,
    spliced: Vec<(SymbolId, TypeId)>,
    holes: Vec<Hole>,
    /// Whether the macro looked at it: `root` has no holes then (`Host::seen_tree`), but the
    /// annotations of its definitions may.
    seen: bool,
}

enum Expr {
    Tree(TNodeId),
    Quote(Unpickled),
}

/// The bit that marks the number of a quote pattern among those of expressions and types.
pub const PATTERN: u32 = 1 << 30;

pub struct Host {
    pub u: Universe,
    pub tpd: Tpd,
    pub names: Names,
    /// The owner of the splice expanded.
    pub owner: SymbolId,
    /// The first symbol defined while the macro runs.
    pub first_made: SymbolId,
    /// The span of the macro expansion, in `sources`.
    pub expansion: Span,
    pub sources: Vec<SourceFile>,
    pub typer: crate::reflect::FromTyper,
    pub settings: Settings,
    exprs: Vec<Expr>,
    types: Vec<TypeId>,
    /// The number `add_type` answers for each type.
    numbers: std::collections::HashMap<TypeId, u32>,
    pub patterns: Vec<QuotePattern>,
    /// What the last quote pattern matched: expressions `Ok`, types `Err`.
    pub matched: Vec<Result<u32, u32>>,
    /// Why the expansion is refused, if it is.
    pub refusal: Option<MacroRefusal>,
    /// The refusal the last native of `QuoteHost` answered, whose kind `refuse` takes when its
    /// `Unsupported` exception has the same text.
    failed: Option<Refusal>,
    pub made: crate::reflect::Made,
    /// The errors and warnings the macro reported, with their spans.
    pub reported: Reports,
    /// The expressions of the definitions a macro annotation returned.
    pub definitions: Option<Vec<u32>>,
    /// Whether a macro annotation runs, whose splice owner is `owner` itself.
    pub annotating: bool,
    pub fresh: FreshNames,
    /// The parameter definitions of the methods `DefDef.apply` defined, by clause.
    pub made_params: std::collections::HashMap<SymbolId, Vec<Vec<TNodeId>>>,
    /// The `this` types of packages made as prefixes of their members, with the packages' paths.
    pub package_paths: std::collections::HashMap<TypeId, TypeId>,
    /// The numbers of the term references to types (`Symbol.termRef` of a type), with their types.
    pub type_term_refs: std::collections::HashMap<u32, SymbolId>,
    /// The numbers of the type references to terms (`Symbol.typeRef` of a term), with their terms.
    pub term_type_refs: std::collections::HashMap<u32, SymbolId>,
    /// The numbers of the types of packages the frontend has no type for.
    pub package_types: std::collections::HashMap<u32, crate::reflect::PackageType>,
    /// The identifiers `Ref` of package values made.
    pub package_refs: std::collections::HashSet<TNodeId>,
    /// The spans of the type trees of the type arguments and type quotes, by number.
    pub type_spans: std::collections::HashMap<u32, Span>,
    /// The lambda type numbered of each binder, which its parameter references refer to.
    pub lambdas: std::collections::HashMap<tasty::Binder, TypeId>,
    /// The lambda types numbered with a binder of their own, by the types they were made from.
    pub rebound: std::collections::HashMap<TypeId, TypeId>,
    /// The binder each binder made for a lambda type numbered with a binder of its own replaces.
    pub binder_origins: std::collections::HashMap<tasty::Binder, tasty::Binder>,
}

impl Host {
    /// A host of the trees and tables of `lent`, which it takes, leaving empty ones.
    pub fn new(
        (u, tpd, names): Tables<'_>,
        owner: SymbolId,
        (expansion, sources, settings): (Span, Vec<SourceFile>, Settings),
    ) -> Host {
        Host {
            first_made: u.next_symbol(),
            u: std::mem::replace(u, Universe::empty()),
            tpd: std::mem::take(tpd),
            names: std::mem::take(names),
            owner,
            expansion,
            sources,
            typer: Default::default(),
            settings,
            exprs: Vec::new(),
            types: Vec::new(),
            numbers: Default::default(),
            patterns: Vec::new(),
            matched: Vec::new(),
            refusal: None,
            failed: None,
            made: Default::default(),
            reported: Vec::new(),
            definitions: None,
            annotating: false,
            fresh: FreshNames::default(),
            made_params: Default::default(),
            package_paths: Default::default(),
            type_term_refs: Default::default(),
            term_type_refs: Default::default(),
            package_types: Default::default(),
            package_refs: Default::default(),
            type_spans: Default::default(),
            lambdas: Default::default(),
            rebound: Default::default(),
            binder_origins: Default::default(),
        }
    }

    /// Hands the trees and tables back to `lent`.
    pub fn restore(&mut self, (u, tpd, names): Tables<'_>) {
        std::mem::swap(u, &mut self.u);
        std::mem::swap(tpd, &mut self.tpd);
        std::mem::swap(names, &mut self.names);
    }

    pub fn add_tree(&mut self, t: TNodeId) -> u32 {
        self.exprs.push(Expr::Tree(t));
        self.exprs.len() as u32 - 1
    }

    /// Quote hole argument `a`: a type tree's type `Err`, else an expression `Ok`.
    pub fn add_hole_arg(&mut self, a: TNodeId) -> Result<u32, u32> {
        match self.tpd.is_type_tree(a) {
            true => Err(self.add_type(self.tpd.tpe(a))),
            false => Ok(self.add_tree(a)),
        }
    }

    /// Gets the tree of expression `expr`, a quote's with the placeholders of its holes until the
    /// macro looks at it (`seen_tree`).
    pub fn tree(&self, expr: u32) -> Fallible<TNodeId> {
        match self.exprs.get(expr as usize).ok_or(Refusal::internal("an Expr the frontend did not make"))? {
            Expr::Tree(t) | Expr::Quote(Unpickled { root: t, .. }) => Ok(*t),
        }
    }

    /// Quote pattern `n`, or the pattern of tree `n` or of quote `n` without holes.
    pub fn pattern(&self, n: u32) -> Option<QuotePattern> {
        match self.exprs.get(n as usize) {
            _ if n & PATTERN != 0 => self.patterns.get((n & !PATTERN) as usize).cloned(),
            Some(Expr::Tree(t)) => Some(QuotePattern::of(*t, &[])),
            Some(Expr::Quote(q)) if q.holes.is_empty() => Some(QuotePattern::of(q.root, &q.spliced)),
            _ => None,
        }
    }

    /// The spliced type symbols of the quotes with the types they stand for.
    pub fn spliced_types(&self) -> Vec<(SymbolId, TypeId)> {
        let quotes = self.exprs.iter().filter_map(|e| match e {
            Expr::Quote(q) => Some(&q.spliced),
            Expr::Tree(_) => None,
        });
        quotes.flatten().copied().collect()
    }

    /// The expressions the macro made or was given, each quote's holes filled; a refusal if
    /// one is open.
    pub fn quoted(&self) -> Fallible<Vec<Quoted>> {
        let quoted = |e: &Expr| match e {
            Expr::Tree(t) => Ok(Quoted::Tree(*t)),
            Expr::Quote(q) => {
                let holes: Option<Vec<_>> =
                    q.holes.iter().map(|h| Some((h.placeholder, h.filled?))).collect();
                let holes = holes.ok_or(Refusal::gap("a quote whose hole the macro left open"))?;
                Ok(Quoted::Quote { root: q.root, spliced: q.spliced.clone(), holes })
            }
        };
        self.exprs.iter().map(quoted).collect()
    }
}
