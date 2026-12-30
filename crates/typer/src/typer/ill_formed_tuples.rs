// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//! The names of the elements of a tuple, and tuples whose names are none (dotty's
//! `checkWellFormedTupleElems`).

use super::{Pt, Refusal, Typer};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{List, NodeId, Tree};

/// Why a name `_1`, `_2`, … is refused, after it.
const IS_SELECTOR: &str =
    "cannot be used as the name of a tuple element because it is a regular tuple selector";

impl Typer<'_> {
    /// Lists the names and values of tuple `trees` if any element is a named argument; `Err` if only
    /// some are, a name repeats or a name is a tuple selector `_1`, `_2`, ….
    pub fn named_elements(&self, trees: List) -> Option<Result<Vec<(String, NodeId)>, Refusal>> {
        let elems = self.ast.items(trees);
        let named: Vec<(String, NodeId)> = elems
            .iter()
            .filter_map(|&e| match *self.ast.tree(e) {
                Tree::NamedArg { name, arg } => Some((self.text(name.name).to_owned(), arg)),
                _ => None,
            })
            .collect();
        match named.len() {
            0 => None,
            n if n < elems.len() => Some(Err(Refusal::gap("tuple of named and unnamed elements"))),
            _ if named.iter().enumerate().any(|(i, (n, _))| named[..i].iter().any(|(m, _)| m == n)) => {
                Some(Err(Refusal::gap("duplicate tuple element name")))
            }
            _ if named.iter().any(|(n, _)| is_tuple_selector(n)) => {
                Some(Err(Refusal::gap("a regular tuple selector `_N` as the name of a tuple element")))
            }
            _ => Some(Ok(named)),
        }
    }

    /// Types tuple expression `id` of `trees`, some of them named, which `named_elements` refuses:
    /// reports what dotty reports and types it on, elements beside unnamed ones without their
    /// names (dotty's `checkWellFormedTupleElems`).
    pub fn typed_ill_formed_tuple(&mut self, id: NodeId, trees: List, pt: Pt, ctx: Ctx) -> TNodeId {
        let elems = self.ast.items(trees).to_vec();
        let mut named: Vec<(String, NodeId)> = Vec::new();
        let mut values = Vec::new();
        for &e in &elems {
            let Tree::NamedArg { name, arg } = *self.ast.tree(e) else {
                values.push(e);
                continue;
            };
            values.push(arg);
            let name = self.text(name.name).to_owned();
            if named.iter().any(|(n, _)| *n == name) {
                self.error(e, "Duplicate tuple element name");
            }
            if is_tuple_selector(&name) {
                self.error(e, format!("{name} {IS_SELECTOR}"));
            }
            named.push((name, arg));
        }
        if named.len() == elems.len() {
            return self.typed_named_tuple(id, named, pt, ctx);
        }

        let is_named = |t: &Self, e: NodeId| matches!(t.ast.tree(e), Tree::NamedArg { .. });
        let mismatch = elems.iter().copied().find(|&e| is_named(self, e) != is_named(self, elems[0]));
        self.error(mismatch.unwrap_or(id), "Illegal combination of named and unnamed tuple elements");
        let span = self.ast.span(id);
        let tuple = self.values_tuple(&values, span);
        self.typed(tuple, pt, ctx)
    }
}

/// Tells whether `name` is that of a tuple selector `_1`, `_2`, ….
fn is_tuple_selector(name: &str) -> bool {
    name.strip_prefix('_').is_some_and(|i| i.parse::<i32>().is_ok())
}
