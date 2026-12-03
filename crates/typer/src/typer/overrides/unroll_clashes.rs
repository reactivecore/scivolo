// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/UnrollDefinitions.scala
//! The forwarders of `@unroll` methods that clash with a declaration (dotty's
//! `UnrollDefinitions`).

use super::super::Typer;
use super::OverrideChecks;
use names::nme;
use syntax::ast::Span;
use tasty::{Kind, SymbolId};

/// The annotation that gives a method forwarders without its parameters from the annotated one on.
const UNROLL: &str = "scala.annotation.unroll";

impl OverrideChecks {
    /// Reports each declaration of `own`, the class's declarations, with the erasure of a
    /// forwarder of an `@unroll` method, as `def foo(x: Int)` beside
    /// `final def foo(x: Int, @unroll y: Int = 0)`; at the declaration, or at the class if it is
    /// the primary constructor (dotty's `UnrollDefinitions`).
    pub fn unroll_clashes(&self, t: &mut Typer<'_>, own: &[SymbolId]) {
        for &unrolled in own {
            let forwarders = forwarder_arities(t, unrolled);
            if forwarders.is_empty() {
                continue;
            }
            let name = t.u.symbol(unrolled).name.clone();
            let (params, result) = t.u.erased_method(unrolled);
            for &d in own {
                if d == unrolled || t.u.symbol(d).name != name || t.u.symbol(d).kind != Kind::Def {
                    continue;
                }
                let (theirs, their_result) = t.u.erased_method(d);
                let same_result = name == nme::CONSTRUCTOR || their_result == result;
                if !same_result || !forwarders.iter().any(|&n| params[..n] == theirs[..]) {
                    continue;
                }
                let what = match name == nme::CONSTRUCTOR {
                    true => format!("constructor {}", t.u.symbol(self.cls).name),
                    false => format!("method {name}"),
                };
                let text = format!(
                    "Unrolled {what} clashes with existing declaration.\n\
                     Please remove the clashing definition, or the @unroll annotation."
                );
                let at = definition_point(t, d).unwrap_or(self.span);
                t.refchecks_errors.push((at, text.into()));
            }
        }
    }
}

/// The numbers of leading parameters of the forwarders of method `m` with one parameter list:
/// one for each `@unroll` parameter, which the forwarder leaves out with those after it.
fn forwarder_arities(t: &mut Typer<'_>, m: SymbolId) -> Vec<usize> {
    let Some([first]) = t.syms.param_clauses.get(&m).map(Vec::as_slice) else { return Vec::new() };
    let first = first.clone();
    (0..first.len()).filter(|&i| t.u.is_annotated(first[i], UNROLL)).collect()
}

/// The point of the name of declaration `d`'s definition.
fn definition_point(t: &Typer<'_>, d: SymbolId) -> Option<Span> {
    let point = t.ast.span(*t.syms.def_trees.get(&d)?).point();
    Some(Span::new(point, point, point))
}
