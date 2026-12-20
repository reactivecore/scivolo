// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/QuotesAndSplices.scala
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//! The type variables a quote pattern starts with, `type t` in `'{ type t; $x: List[t] }`.

use super::Typer;
use crate::ctx::{Ctx, Level};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::flags::CASE;
use syntax::ast::{NodeId, TName, Tree};

/// A quote pattern's body after the type variables it starts with.
pub struct AfterTypeVariables {
    /// A bind of each type variable.
    pub binds: Vec<TNodeId>,
    /// The body after their definitions.
    pub body: NodeId,
    /// The context of `body`, which sees them.
    pub ctx: Ctx,
}

impl Typer<'_> {
    /// Types the type variables that quote pattern body `body` defines at its start, in context
    /// `ctx` of the quote, and enters them in the pattern's scope (dotty's
    /// `desugar.quotedPatternTypeVariables` and `typedQuotePattern`). Reports aliases, as `type t = Int`, and context bounds.
    pub fn typed_quote_type_definitions(&mut self, body: NodeId, ctx: Ctx) -> AfterTypeVariables {
        let (defs, body) = self.split_type_definitions(body);
        if defs.is_empty() {
            return AfterTypeVariables { binds: Vec::new(), body, ctx };
        }

        let level = self.levels.push(Some(ctx.level), Level::Scope(Vec::new()));
        let ctx = Ctx { level, ..ctx };
        self.index(&defs, ctx);
        let typed = self.typed_stats(&defs, ctx);
        let binds = typed.into_iter().filter_map(|def| self.defined_type_bind(def)).collect();
        AfterTypeVariables { binds, body, ctx }
    }

    /// Splits quote pattern body `body` into the type variable definitions it starts with, marked
    /// `Case`, without those with context bounds, and the rest.
    fn split_type_definitions(&mut self, body: NodeId) -> (Vec<NodeId>, NodeId) {
        let Tree::Block { stats, expr: Some(expr) } = *self.ast.tree(body) else {
            return (Vec::new(), body);
        };
        let stats = self.ast.items(stats).to_vec();
        let count = stats.iter().take_while(|&&s| self.is_type_variable_definition(s)).count();
        let (defs, rest) = stats.split_at(count);
        let defs = defs.iter().filter_map(|&d| self.checked_type_definition(d)).collect();

        let rest = match rest {
            [] => expr,
            _ => {
                let stats = self.ast.list(rest);
                self.ast.derived(body, Tree::Block { stats, expr: Some(expr) })
            }
        };
        (defs, rest)
    }

    /// Whether statement `s` is `type t` of a variable's name, not back-quoted.
    fn is_type_variable_definition(&self, s: NodeId) -> bool {
        matches!(*self.ast.tree(s), Tree::TypeDef { name, .. } if self.is_var_pattern(s, self.text(name.name)))
    }

    /// Type variable definition `def` marked `Case`, reported if it is an alias; `None`, reported,
    /// if it has context bounds.
    fn checked_type_definition(&mut self, def: NodeId) -> Option<NodeId> {
        let Tree::TypeDef { name, rhs, mods } = *self.ast.tree(def) else { return None };
        let bounds = match *self.ast.tree(rhs) {
            Tree::LambdaTypeTree { body, .. } => body,
            _ => rhs,
        };
        let span = self.ast.span(def);
        match self.ast.tree(bounds) {
            Tree::TypeBoundsTree { .. } => {}
            Tree::ContextBounds { .. } => {
                self.error_at(span, "Quote type variable definition cannot have context bounds");
                return None;
            }
            _ => self.error_at(span, "Quote type variable definition cannot be an alias"),
        }
        let mut mods = self.ast.modifiers(mods).clone();
        mods.flags = mods.flags.or(CASE);
        let mods = self.ast.mods(mods);
        Some(self.ast.derived(def, Tree::TypeDef { name, rhs, mods }))
    }

    /// Enters the type variable that typed definition `def` defines in the pattern's scope; a bind
    /// of it.
    fn defined_type_bind(&mut self, def: TNodeId) -> Option<TNodeId> {
        let T::TypeDef { name, .. } = *self.tpd.tree(def) else { return None };
        let sym = self.tpd.sym(def)?;
        self.enter_quoted_type_var(sym);
        let info = self.u.info(sym);
        Some(self.type_var_bind(TName { name: name.name, is_type: true }, sym, info, self.tpd.span(def)))
    }
}
