// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//! The `-Wunused` check (dotty's `CheckUnused`): each reference of a source file is resolved again
//! against the definitions and imports around it, as the typer found it, and an import selector,
//! private member, local, parameter or pattern variable no reference uses is reported.

mod defs;
mod exempt;
mod imports;
mod members;
mod params;
mod patterns;
mod prefixes;
mod references;
mod report;
mod resolve;
mod scoped;
mod trivial;
mod usage;
mod walk;

use crate::Typer;
use crate::tpd::TNodeId;
use imports::{Import, Warnable};
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use syntax::source::Offset;
use tasty::SymbolId;

/// A scope around the tree being checked: a definition's (dotty's context owner) or an import's.
#[derive(Clone, Copy)]
enum Scope {
    Owner(SymbolId),
    Import(usize),
}

/// A definition or pattern variable that may be reported: its symbol and the span of its name.
#[derive(Clone, Copy)]
pub struct Def {
    sym: SymbolId,
    span: Span,
}

/// The check of one typed source file for unused imports and definitions, over its trees as typed
/// and again after inlining (dotty's `CheckUnused` phases `PostTyper` and `PostInlining`).
pub struct CheckUnused {
    /// The tree of the source file.
    root: TNodeId,
    /// The definitions of the file.
    defined: FxHashSet<SymbolId>,
    /// The imports of the walk, by their scopes.
    imports: Vec<Import>,
    /// The scopes around the tree being checked, innermost last.
    scopes: Vec<Scope>,
    /// The spans of the inline calls whose expansions hold the tree being checked.
    inlineds: Vec<Span>,
    /// The inline calls checked so far.
    calls: FxHashSet<TNodeId>,
    /// How many inline methods hold the tree being checked.
    inliners: u32,
    /// Whether the walk records the selectors and definitions to report: on the trees as typed.
    registering: bool,
    /// The selectors that may be reported, of the imports outside inline code.
    warnable: Vec<Warnable>,
    /// The import selectors some reference resolves to, by their start and end.
    used: FxHashSet<(Offset, Offset)>,
    /// The file imports `scala.compiletime.testing`, whose code dotty erases: nothing is reported.
    nullified: bool,
    /// The definitions that may be reported (dotty's `RefInfos.defs`).
    defs: Vec<Def>,
    /// The pattern variables that may be reported (dotty's `RefInfos.pats`).
    pats: Vec<Def>,
    /// The symbols referenced (dotty's `RefInfos.refs`).
    refs: FxHashSet<SymbolId>,
    /// The variables assigned (dotty's `RefInfos.asss`).
    assigned: FxHashSet<SymbolId>,
    /// The methods whose parameters are not reported (dotty's `RefInfos.skip`).
    skip: FxHashSet<SymbolId>,
    /// The definitions and pattern variables not reported (dotty's `RefInfos.nowarn`).
    nowarn: FxHashSet<SymbolId>,
    /// The definition and pattern trees whose symbols are not reported (dotty's `NoWarn`).
    quiet: FxHashSet<TNodeId>,
    /// The left sides of assignments, which do not read the variable.
    targets: FxHashSet<TNodeId>,
    /// The definitions made of patterns (dotty's `PatternVar`).
    pattern_vars: FxHashSet<SymbolId>,
}

/// The checks of the source files of a unit, between the walks over their trees.
#[derive(Default)]
pub struct UnusedChecks(Vec<CheckUnused>);

impl CheckUnused {
    /// Records the import selector at `span` as used.
    fn use_selector(&mut self, span: Span) {
        self.used.insert((span.start(), span.end()));
    }
}

impl Typer<'_> {
    /// Resolves the references of typed source files `files` to the definitions and imports around
    /// them under any `-Wunused` choice (or `-Wall`), as typed; none outside it or in the REPL.
    pub fn check_unused(&mut self, files: &[TNodeId]) -> UnusedChecks {
        if !self.lints.any_unused() || self.interactive {
            return UnusedChecks::default();
        }
        let mut checks = Vec::new();
        let pattern_vars = defs::pattern_vars(self);
        for &root in files {
            let mut check = CheckUnused {
                root,
                defined: walk::definitions(self, root),
                imports: Vec::new(),
                scopes: Vec::new(),
                inlineds: Vec::new(),
                calls: FxHashSet::default(),
                inliners: 0,
                registering: true,
                warnable: Vec::new(),
                used: FxHashSet::default(),
                nullified: false,
                defs: Vec::new(),
                pats: Vec::new(),
                refs: FxHashSet::default(),
                assigned: FxHashSet::default(),
                skip: FxHashSet::default(),
                nowarn: FxHashSet::default(),
                quiet: FxHashSet::default(),
                targets: FxHashSet::default(),
                pattern_vars: pattern_vars.clone(),
            };
            check.walk(self, root);
            checks.push(check);
        }
        UnusedChecks(checks)
    }

    /// Resolves the references of the source files of `checks` again after inlining, those of
    /// `summonInline` and of the code of macros, then reports what no reference uses, in the order
    /// of their positions, as warnings of dotty's phase after the pattern matcher (dotty's
    /// `reportUnused`).
    pub fn report_unused(&mut self, checks: UnusedChecks) {
        for mut check in checks.0 {
            check.registering = false;
            check.imports.clear();
            check.calls.clear();
            check.walk(self, check.root);
            if !check.nullified {
                check.report(self);
            }
        }
    }
}
