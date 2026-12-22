// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//! The `-Wunused` check (dotty's `CheckUnused`), of imports so far: each reference of a source file
//! is resolved again against the definitions and imports around it, as the typer found it, and an
//! import selector no reference resolves to is reported.

mod imports;
mod members;
mod prefixes;
mod references;
mod resolve;
mod scoped;
mod walk;

use crate::Typer;
use crate::tpd::TNodeId;
use imports::{Import, Warnable};
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use syntax::config::Lint;
use syntax::source::Offset;
use tasty::SymbolId;

/// A scope around the tree being checked: a definition's (dotty's context owner) or an import's.
#[derive(Clone, Copy)]
enum Scope {
    Owner(SymbolId),
    Import(usize),
}

/// The check of one typed source file for unused imports, over its trees as typed and again
/// after inlining (dotty's `CheckUnused` phases `PostTyper` and `PostInlining`).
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
    /// Whether the walk records the selectors to report: on the trees as typed.
    registering: bool,
    /// The selectors that may be reported, of the imports outside inline code.
    warnable: Vec<Warnable>,
    /// The import selectors some reference resolves to, by their start and end.
    used: FxHashSet<(Offset, Offset)>,
    /// The file imports `scala.compiletime.testing`, whose code dotty erases: nothing is reported.
    nullified: bool,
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
    /// Resolves the references of typed source files `files` to the imports around them under
    /// `-Wunused:imports` (or `linted`, `all`, `-Wall`), as typed; none outside it or in the REPL.
    pub fn check_unused(&mut self, files: &[TNodeId]) -> UnusedChecks {
        if !self.lints.has(Lint::UnusedImports) || self.interactive {
            return UnusedChecks::default();
        }
        let mut checks = Vec::new();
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
            };
            check.walk(self, root);
            checks.push(check);
        }
        UnusedChecks(checks)
    }

    /// Resolves the references of the source files of `checks` again after inlining, those of
    /// `summonInline` and of the code of macros, then reports each import selector no reference
    /// resolved to, at the selector, in the order of the selectors, as warnings of dotty's phase
    /// after the pattern matcher (dotty's `checkImports` and `UnusedSymbol.imports`).
    pub fn report_unused(&mut self, checks: UnusedChecks) {
        for mut check in checks.0 {
            check.registering = false;
            check.imports.clear();
            check.calls.clear();
            check.walk(self, check.root);
            if !check.nullified {
                check.report_imports(self);
            }
        }
    }
}
