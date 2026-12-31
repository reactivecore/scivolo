// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//! The context bounds of the type parameters of polymorphic functions (dotty's
//! `desugarContextBounds`).

use super::Typer;
use syntax::ast::{List, NodeId, TName, Tree};

/// An evidence parameter: its name and its context bound.
pub type Evidence = (TName, NodeId);

impl Typer<'_> {
    /// Type parameters `targs` without their context bounds, and the evidence of those bounds,
    /// named by the bound or `evidence$N` (dotty's `desugarContextBounds`).
    pub fn poly_evidence(&mut self, targs: List) -> (List, Vec<Evidence>) {
        let mut evidence = Vec::new();
        let mut unnamed = 0;
        let items = self.ast.items(targs).to_vec();
        let mut mapped = Vec::new();
        for &t in &items {
            let Tree::TypeDef { name, rhs, mods } = *self.ast.tree(t) else {
                mapped.push(t);
                continue;
            };
            let bounds = self.without_context_bounds(rhs, &mut evidence, &mut unnamed);
            mapped.push(match bounds == rhs {
                true => t,
                false => self.ast.derived(t, Tree::TypeDef { name, rhs: bounds, mods }),
            });
        }
        let targs = if mapped == items { targs } else { self.ast.list(&mapped) };
        (targs, evidence)
    }

    /// Removes the context bounds from the right-hand side `rhs` of a type parameter, also within
    /// the parameters of a higher-kinded one as `F[_]: Monad`, and adds them to `evidence`, counting
    /// those without a name in `unnamed`.
    fn without_context_bounds(
        &mut self,
        rhs: NodeId,
        evidence: &mut Vec<Evidence>,
        unnamed: &mut u32,
    ) -> NodeId {
        let (bounds, cx_bounds) = match *self.ast.tree(rhs) {
            Tree::ContextBounds { bounds, cx_bounds } => (bounds, cx_bounds),
            Tree::LambdaTypeTree { tparams, body } => {
                let bounds = self.without_context_bounds(body, evidence, unnamed);
                if bounds == body {
                    return rhs;
                }
                return self.ast.derived(rhs, Tree::LambdaTypeTree { tparams, body: bounds });
            }
            _ => return rhs,
        };
        for bound in self.ast.items(cx_bounds).to_vec() {
            let name = match *self.ast.tree(bound) {
                Tree::ContextBoundTypeTree { own_name, .. } if !self.text(own_name.name).is_empty() => {
                    own_name
                }
                _ => {
                    *unnamed += 1;
                    TName { name: self.name(&format!("evidence${unnamed}")), is_type: false }
                }
            };
            evidence.push((name, bound));
        }
        bounds
    }
}
