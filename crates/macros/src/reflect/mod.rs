//! The `quotes.reflect` operations of the overlay's `ReflectImpl` by name: terms are expression
//! numbers, types type numbers, symbols the frontend's symbol numbers (`-1` for none), constants
//! a kind, two words and a text.

mod answers;
mod changed_owners;
mod classes;
mod completing;
mod compound_members;
mod constants;
mod copies;
mod copy_refusals;
mod declarations;
mod decode;
mod default_args;
mod definition_trees;
mod definitions;
mod encode;
mod eta;
mod filled_holes;
mod from_symbol;
mod implicits;
mod imports;
mod inlined;
mod inlined_files;
mod java_flags;
mod known_flags;
mod lambda_types;
mod lambda_variances;
mod lifting;
mod made;
mod member_denots;
mod member_merge;
mod members;
mod method_infos;
mod named_arguments;
mod on_demand;
mod ops;
mod overload_alternatives;
mod overload_ranking;
mod overloads;
mod package_listing;
mod package_loader;
mod package_members;
mod package_type_text;
mod package_types;
mod package_values;
mod param_refs;
mod positions;
mod prefix_members;
mod quote_files;
mod quote_positions;
mod reports;
mod signatures;
mod splice_owners;
mod static_ref;
mod stubs;
mod symbol_flags;
mod symbol_positions;
mod symbols;
mod term_type_refs;
mod terms;
mod translucent;
mod tree_kinds;
mod tree_parts;
mod trees;
mod type_kinds;
mod type_match;
mod type_members;
mod type_reprs;
mod type_term_refs;
mod types;

pub use completing::COMPLETING;
pub use implicits::FromTyper;
pub use package_types::{PACKAGE_TYPE_REF, PackageType};
pub use symbols::Made;
pub use term_type_refs::TERM_TYPE_REF;
pub use type_term_refs::TYPE_TERM_REF;

use crate::host::Host;
use typer::Refusal;
use typer::inlining::Reflect;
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

impl Host {
    /// Lends the trees and tables to an operation of the typer.
    pub fn reflect(&mut self) -> Reflect<'_> {
        let span = self.expansion;
        Reflect { u: &mut self.u, tpd: &mut self.tpd, names: &mut self.names, span }
    }
}
