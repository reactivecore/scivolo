//! What a running macro asks the typer, with its answers (ADR 0156).

use crate::tpd::TNodeId;
use tasty::{SymbolId, TypeId};

/// An implicit search of a macro: of an argument of type `pt`, the candidates `ignored` left out
/// (`Implicits.searchIgnoring`), the givens and implicits `locals` of its quotes and owners in
/// scope, by nested scope, outermost first, in the definition `owner`, as the value of the quote
/// around the splice that searches; `None` for the one around the expansion.
#[derive(Clone, PartialEq, Debug)]
pub struct Search {
    pub pt: TypeId,
    pub ignored: Vec<SymbolId>,
    pub locals: Vec<Vec<SymbolId>>,
    pub owner: Option<SymbolId>,
    /// How many other definitions with the name and owners of `owner` the macro searched in before:
    /// 1 for the second `x` of `'{ { val x = $a; x }; { val x = $b; x } }`.
    pub same_named: usize,
}

impl Search {
    /// Makes the search of an argument of type `pt` from an expansion.
    pub fn of(pt: TypeId) -> Search {
        Search { pt, ignored: Vec::new(), locals: Vec::new(), owner: None, same_named: 0 }
    }
}

/// The type of an argument of an overloaded call a macro builds, and its name for `x = 1`.
#[derive(Clone, PartialEq, Debug)]
pub struct CallArg {
    pub name: Option<String>,
    pub tpe: TypeId,
}

/// An overloaded call a macro builds (`Select.overloaded`): of one of the methods `members` of a
/// value of type `qual`, with `targs` type arguments and the arguments `args`, its result expected
/// to be a `to`, if given.
#[derive(Clone, PartialEq, Debug)]
pub struct OverloadedCall {
    pub qual: TypeId,
    pub members: Vec<SymbolId>,
    pub targs: usize,
    pub args: Vec<CallArg>,
    pub to: Option<TypeId>,
}

/// What a macro asks the typer between runs: an implicit search, the children of a sealed
/// class without TASTy, which dotty's `children` finds after completing the classes beside it,
/// to complete a definition of the run whose type is still to be typed, which method an
/// overloaded call is of, or which single abstract method type a function value of type
/// `function` gets as an argument of a parameter of type `formal`.
#[derive(Clone, PartialEq, Debug)]
pub enum Question {
    Implicit(Search),
    Children(SymbolId),
    Complete(SymbolId),
    Overloaded(OverloadedCall),
    Sam { function: TypeId, formal: TypeId },
}

/// The typer's answer to a macro's question: of a search, the argument found, none fitting, or
/// several fitting with none ranking above the others (dotty's `AmbiguousImplicits`), a failure
/// with its explanation; the children asked for; that the definition is completed; the method
/// chosen, `None` if none or several apply; the type of the function value, `None` for its own.
#[derive(Clone, PartialEq, Debug)]
pub enum Answer {
    Found(TNodeId),
    Missing(String),
    Ambiguous(String),
    Children(Vec<SymbolId>),
    Completed,
    Chosen(Option<SymbolId>),
    Sam(Option<TypeId>),
}

/// A run of a macro parked in a question to the typer, by the number of its expansion.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ParkedRun(pub u32);

/// The questions of the earlier runs of an expansion, and how it goes on.
#[derive(Clone, Default)]
pub struct Asked {
    /// The questions with their answers.
    pub answered: Vec<(Question, Answer)>,
    /// The run parked in the last question, which `answered` answers.
    pub parked: Option<ParkedRun>,
    /// Whether the parked run is given up rather than resumed.
    pub abandon: bool,
}
