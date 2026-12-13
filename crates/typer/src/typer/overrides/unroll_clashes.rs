// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/UnrollDefinitions.scala
//! The forwarders of `@unroll` methods that clash with a declaration (dotty's
//! `UnrollDefinitions`).

use super::super::Typer;
use super::OverrideChecks;
use names::{name_kinds, nme};
use syntax::ast::flags as f;
use syntax::ast::{Span, Tree};
use tasty::defn::UNROLL;
use tasty::{Kind, SymbolId};

impl OverrideChecks {
    /// Reports each declaration of `own`, the class's declarations, with the erasure of a
    /// forwarder of an `@unroll` method, as `def foo(x: Int)` beside
    /// `final def foo(x: Int, @unroll y: Int = 0)`; at the declaration, or at the class if it is
    /// the primary constructor (dotty's `UnrollDefinitions`).
    pub fn unroll_clashes(&self, t: &mut Typer<'_>, own: &[SymbolId]) {
        for &unrolled in own {
            self.unrolled_params(t, unrolled);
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
                t.refchecks_error(at, text);
            }
        }
    }

    /// Reports method `m` at its definition if several of its parameter lists have an `@unroll`
    /// parameter, else each parameter from the first `@unroll` one on that has no default argument
    /// (dotty's `generateSingleForwarder`).
    fn unrolled_params(&self, t: &mut Typer<'_>, m: SymbolId) {
        if t.u.symbol(m).kind != Kind::Def || t.u.symbol(m).name.contains(name_kinds::DEFAULT_GETTER) {
            return;
        }
        let clauses = t.syms.param_clauses.get(&m).cloned().unwrap_or_default();
        let mut unrolled = clauses.iter().filter_map(|c| {
            let first = c.iter().position(|&p| t.u.is_annotated(p, UNROLL))?;
            Some(c[first..].to_vec())
        });
        let Some(params) = unrolled.next() else { return };
        if unrolled.next().is_some() {
            let text = "Cannot have multiple parameter lists containing `@unroll` annotation";
            let at = t.syms.def_trees.get(&m).map_or(self.span, |&d| t.ast.span(d));
            return t.refchecks_error(at, text);
        }
        for p in params {
            if t.syms.flags_of(p).is(f::HAS_DEFAULT) {
                continue;
            }
            let (method, name) = (t.syms.described(t.u, m), t.u.symbol(p).name.clone());
            let class = t.syms.described(t.u, self.cls);
            let text =
                format!("Cannot unroll {method} in {class} because parameter {name} needs a default value");
            t.refchecks_error(param_point(t, m, &name).unwrap_or(self.span), text);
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

/// The point of parameter `name` in the definition of method `m`.
fn param_point(t: &Typer<'_>, m: SymbolId, name: &str) -> Option<Span> {
    let clauses = t.def_clauses(*t.syms.def_trees.get(&m)?);
    let param = clauses
        .into_iter()
        .flatten()
        .find(|&p| matches!(*t.ast.tree(p), Tree::ValDef { name: n, .. } if t.text(n.name) == name))?;
    Some(t.ast.span(param).focus())
}

/// The point of the name of declaration `d`'s definition.
fn definition_point(t: &Typer<'_>, d: SymbolId) -> Option<Span> {
    let point = t.ast.span(*t.syms.def_trees.get(&d)?).point();
    Some(Span::new(point, point, point))
}
