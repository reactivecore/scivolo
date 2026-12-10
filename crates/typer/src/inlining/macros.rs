//! What expanding a macro asks of the one who runs macro implementations (ADR 0029).

use super::Lent;
use crate::tpd::TNodeId;
use crate::typer::{Recorded, Refusal, RefusalKind};
use syntax::ast::Span;
use syntax::ast::constant::Constant;
use syntax::diag::Level;
use tasty::{SymbolId, TypeId};

/// The refusal of a macro call whose implementation the unit defines: the build tool compiles
/// the calling file after the others (dotty's `CompilationUnit.suspend`).
pub const SUSPENDED: Refusal = Refusal::suspended("a macro implementation defined in the same run");

/// An argument of a macro implementation: a quoted expression, a type, the `Quotes`, a literal or
/// the elements of a repeated parameter.
#[derive(Clone, Debug)]
pub enum MacroArg {
    Expr(TNodeId),
    /// A type and the span of its type tree.
    Type(TypeId, Span),
    Quotes,
    Literal(Constant),
    Varargs(Vec<MacroArg>),
}

impl MacroArg {
    /// The trees of the quoted expressions of `args`.
    pub fn exprs(args: &[MacroArg]) -> Vec<TNodeId> {
        let one = |a: &MacroArg| match a {
            MacroArg::Expr(t) => vec![*t],
            MacroArg::Varargs(elems) => MacroArg::exprs(elems),
            _ => Vec::new(),
        };
        args.iter().flat_map(one).collect()
    }
}

/// A call of macro implementation `method` on static object `receiver` with `args`, from a
/// splice owned by `owner`; its result applied to the `Quotes` `context` times.
pub struct MacroCall {
    pub method: SymbolId,
    pub receiver: SymbolId,
    pub context: u32,
    pub args: Vec<MacroArg>,
    pub owner: SymbolId,
    pub span: Span,
    /// The span of the outermost inline call expanded (dotty's `Position.ofMacroExpansion`).
    pub expansion: Span,
    /// The implicit searches of earlier runs of the expansion, with their answers.
    pub searched: Vec<(Search, Answer)>,
    /// Whether it expands while the typer runs (dotty's `CompilationInfo.isWhileTyping`).
    pub while_typing: bool,
    /// The run parked in the last search, which `searched` answers.
    pub parked: Option<ParkedRun>,
    /// Whether the parked run is given up rather than resumed.
    pub abandon: bool,
    /// The values and methods whose inferred type is being typed, which the macro may not complete.
    pub completing: Vec<SymbolId>,
}

/// An implicit search of a macro: of an argument of type `pt`, the candidates `ignored` left out
/// (`Implicits.searchIgnoring`), the givens and implicits `locals` of its quotes and owners in
/// scope, by nested scope, outermost first.
#[derive(Clone, PartialEq, Debug)]
pub struct Search {
    pub pt: TypeId,
    pub ignored: Vec<SymbolId>,
    pub locals: Vec<Vec<SymbolId>>,
}

/// The typer's answer to a macro's implicit search: the argument found, none fitting, or several
/// fitting with none ranking above the others (dotty's `AmbiguousImplicits`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Answer {
    Found(TNodeId),
    Missing,
    Ambiguous,
}

/// The call of `transform` of macro annotation `annotation`, a typed `new`, on `definition` and
/// its `companion`, owned by `owner` (dotty's `MacroAnnotations.callMacro`).
pub struct AnnotationCall {
    pub annotation: TNodeId,
    pub definition: TNodeId,
    pub companion: Option<TNodeId>,
    pub owner: SymbolId,
    pub span: Span,
}

/// An expression a macro made or was given, by number.
#[derive(Clone, Debug)]
pub enum Quoted {
    /// A tree of the splice's arguments or of a hole's.
    Tree(TNodeId),
    /// An unpickled quote: its tree, the types its spliced type definitions stand for, and the
    /// expression filling each of its term holes.
    Quote { root: TNodeId, spliced: Vec<(SymbolId, TypeId)>, holes: Vec<(TNodeId, u32)> },
}

/// What a macro expansion made: its expressions and the numbers of those returned, one for a
/// splice, the definitions for a macro annotation; the warnings it reported.
pub struct Expanded {
    pub exprs: Vec<Quoted>,
    pub results: Vec<u32>,
    pub warnings: Reports,
    /// The implicit arguments the typer found for it, which keep their spans in holes.
    pub found: Vec<TNodeId>,
    /// The annotations of the classes it made (`Symbol.newClass(.., clsAnnotations = ..)`).
    pub annotations: Annotations,
}

/// The errors and warnings a macro reported (`quotes.reflect.report`), with their spans.
pub type Reports = Vec<(Level, Span, String)>;

/// The refusal of a macro expansion: its text, which some make at run time, and its kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MacroRefusal {
    pub text: String,
    pub kind: RefusalKind,
}

impl MacroRefusal {
    /// Creates the refusal of a construct outside the subset, named by `text`.
    pub fn gap(text: impl Into<String>) -> Self {
        MacroRefusal { text: text.into(), kind: RefusalKind::Gap }
    }

    /// Records the refusal at `at`.
    pub fn at(&self, at: Span) -> Recorded {
        Recorded { at, text: self.text.clone(), kind: self.kind, error: None }
    }
}

impl From<Refusal> for MacroRefusal {
    fn from(r: Refusal) -> Self {
        MacroRefusal { text: r.text.to_owned(), kind: r.kind }
    }
}

pub enum MacroError {
    /// The macro needs what the frontend does not support.
    Unsupported(MacroRefusal),
    /// The macro failed, with the message dotty reports and the warnings before.
    Failed(Reports, String),
    /// The macro reported errors (`report.error`, `errorAndAbort`), and maybe warnings.
    Reported(Reports),
    /// The macro threw `StopMacroExpansion` without reporting an error, with its warnings.
    Aborted(Reports),
    /// The macro made a search `searched` lacks: its run parked in it, resumed with the answer,
    /// or, if none parked, run again once the typer has made it (ADR 0156).
    Search(Search, Option<ParkedRun>),
}

/// A run of a macro parked in an implicit search, by the number of its expansion.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ParkedRun(pub u32);

/// The typed annotations of the unit's definitions, by symbol.
pub type Annotations = rustc_hash::FxHashMap<SymbolId, Vec<TNodeId>>;

/// Runs macro implementations, which see the annotations `annotations`.
pub trait Macros {
    fn expand(
        &mut self,
        lent: Lent<'_>,
        call: &MacroCall,
        annotations: &Annotations,
    ) -> Result<Expanded, MacroError>;

    /// Runs the `transform` of a macro annotation.
    fn expand_annotation(
        &mut self,
        lent: Lent<'_>,
        call: &AnnotationCall,
        annotations: &Annotations,
    ) -> Result<Expanded, MacroError>;
}
