// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//! Variables in refined type trees: a getter and a setter each (dotty's `refinedTypeToClass`).

use super::Typer;
use names::{nme, tpnme};
use syntax::ast::flags::{ACCESS_FLAGS, MUTABLE, SYNTHETIC, SYNTHETIC_TERM_PARAM};
use syntax::ast::modifiers::Modifiers;
use syntax::ast::span::Span;
use syntax::ast::{NodeId, TName, Tree};

impl Typer<'_> {
    /// Replaces each `var x: T` of refinements `items` by `def x: T` and
    /// `def x_=(x$1: T): scala.Unit`, both keeping only its access flags; `Err` with the
    /// refinement that defines `x` or `x_=` beside the variable, which dotty reports as
    /// conflicting definitions (E120).
    pub fn expand_var_refinements(&mut self, items: &[NodeId]) -> Result<Vec<NodeId>, NodeId> {
        let mut expanded = Vec::with_capacity(items.len());
        let mut accessors = Vec::new();
        let mut written = Vec::new();
        for &r in items {
            let (name, tpt, rhs, mods) = match *self.ast.tree(r) {
                Tree::ValDef { name, tpt, rhs, mods } => (name, tpt, rhs, mods),
                Tree::DefDef { name, .. } => {
                    written.push((name.name, r));
                    expanded.push(r);
                    continue;
                }
                _ => {
                    expanded.push(r);
                    continue;
                }
            };
            let m = self.ast.modifiers(mods).clone();
            if !m.flags.is(MUTABLE) {
                written.push((name.name, r));
                expanded.push(r);
                continue;
            }

            let flags = m.flags.and(ACCESS_FLAGS.or(SYNTHETIC));
            let accessor_mods = self.ast.mods(Modifiers { flags, ..m.clone() });
            let no_clauses = self.ast.clauses(&[]);
            let getter = Tree::DefDef { name, paramss: no_clauses, tpt, rhs, mods: accessor_mods };
            expanded.push(self.ast.derived(r, getter));

            let param_name = TName { name: self.name(nme::X_1), is_type: false };
            let param_mods = self.ast.mods(Modifiers { flags: SYNTHETIC_TERM_PARAM, ..Modifiers::default() });
            let param = self.ast.node(Tree::ValDef { name: param_name, tpt, rhs: None, mods: param_mods });
            self.ast.with_span(param, self.ast.span(tpt).to_synthetic());
            let clause = self.ast.list(&[param]);
            let paramss = self.ast.clauses(&[clause]);
            let setter_name = names::name_kinds::setter(self.text(name.name));
            let setter_name = TName { name: self.name(&setter_name), is_type: false };
            let unit = self.root_scala_unit(self.ast.span(r).end_pos());
            let setter =
                Tree::DefDef { name: setter_name, paramss, tpt: unit, rhs: None, mods: accessor_mods };
            expanded.push(self.ast.derived(r, setter));
            accessors.extend([name.name, setter_name.name]);
        }

        match written.into_iter().find(|(name, _)| accessors.contains(name)) {
            Some((_, clash)) => Err(clash),
            None => Ok(expanded),
        }
    }

    /// Builds the type tree `_root_.scala.Unit` at `span` (dotty's `untpd.scalaUnit`).
    fn root_scala_unit(&mut self, span: Span) -> NodeId {
        let root = TName { name: self.name(nme::ROOT_PKG), is_type: false };
        let mut tree = self.ast.node(Tree::Ident { name: root });
        self.ast.with_span(tree, span);
        for (part, is_type) in [(nme::SCALA, false), (tpnme::UNIT, true)] {
            let name = TName { name: self.name(part), is_type };
            tree = self.ast.node(Tree::Select { qualifier: tree, name });
            self.ast.with_span(tree, span);
        }
        tree
    }
}
