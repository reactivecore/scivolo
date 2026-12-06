//! The `quotes.reflect` operations of the overlay's `ReflectImpl` by name: terms are expression
//! numbers, types type numbers, symbols the frontend's symbol numbers (`-1` for none), constants
//! a kind, two words and a text.

mod class_term_refs;
mod classes;
mod compound_members;
mod constants;
mod copies;
mod declarations;
mod decode;
mod default_args;
mod definitions;
mod encode;
mod eta;
mod filled_holes;
mod from_symbol;
mod implicits;
mod imports;
mod lambda_types;
mod lambda_variances;
mod made;
mod members;
mod ops;
mod overloads;
mod positions;
mod reports;
mod signatures;
mod symbol_flags;
mod symbols;
mod terms;
mod tree_kinds;
mod tree_parts;
mod trees;
mod type_kinds;
mod type_match;
mod type_members;
mod type_reprs;
mod types;

pub use class_term_refs::CLASS_TERM_REF;
pub use implicits::{FromTyper, SEARCH};
pub use symbols::Made;

use crate::host::Host;
use typer::inlining::Reflect;
use typer::{Refusal, RefusalKind};
use vm::Reflected;

/// A result of the expansion, or the refusal that ends it.
pub type Fallible<T> = Result<T, Refusal>;

type Answer = Fallible<Reflected>;

/// The refusal of an operation not in the table of `ops`.
const UNKNOWN: Refusal = Refusal::gap("a quotes.reflect operation the frontend does not know");

/// Refuses a construct outside the supported subset, named by `text`.
fn unsupported<T>(text: &'static str) -> Fallible<T> {
    Err(Refusal::gap(text))
}

/// Creates the refusal of a state the expansion does not expect, e.g. a number of an expression
/// the frontend did not hand out.
pub const fn internal(text: &'static str) -> Refusal {
    Refusal { text, kind: RefusalKind::Internal }
}

impl Host {
    fn reflect(&mut self) -> Reflect<'_> {
        let span = self.expansion;
        Reflect { u: &mut self.u, tpd: &mut self.tpd, names: &mut self.names, span }
    }
}
