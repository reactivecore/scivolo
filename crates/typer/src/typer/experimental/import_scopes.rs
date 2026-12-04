// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/config/Feature.scala

use super::super::Typer;
use super::super::top_level_annotations::experimental_import;
use crate::tpd::{self, TNodeId, Tpd, Tree as T, Walk};
use rustc_hash::FxHashSet;
use tasty::SymbolId;

/// The statement sequences a walk is in, each with whether an experimental language import that
/// makes code experimental came before in it: dotty's import contexts as `mapStatements` builds
/// them and `isExperimentalEnabledByImport` reads them.
pub struct ImportScopes {
    /// The imports that make code experimental.
    enabling: FxHashSet<TNodeId>,
    /// For each enclosing package, template and block, outermost first: whether one of
    /// `enabling` came before in its statements.
    enclosing: Vec<bool>,
}

impl ImportScopes {
    /// Starts a walk of typed unit `root`, finding its experimental language imports that make
    /// code experimental (dotty's `experimentalAutoEnableFeatures`).
    pub fn of(t: &mut Typer, root: TNodeId) -> ImportScopes {
        let mut imports = Vec::new();
        let mut enter = |tpd: &mut Tpd, n: TNodeId, _: SymbolId| {
            if matches!(tpd.tree(n), T::Import { export: false, .. }) {
                imports.push(n);
            }
            Walk::Children
        };
        let owner = t.u.root();
        tpd::traverse(&mut t.tpd, root, owner, &mut enter);
        let enabling = |&i: &TNodeId| match *t.tpd.tree(i) {
            T::Import { expr, selectors, .. } => experimental_import(t, expr, selectors).is_some(),
            _ => false,
        };
        ImportScopes { enabling: imports.into_iter().filter(enabling).collect(), enclosing: Vec::new() }
    }

    /// Enters tree `n`, opening a scope where it holds statements.
    pub fn enter(&mut self, tpd: &Tpd, n: TNodeId) {
        if holds_statements(tpd, n) {
            self.enclosing.push(false);
        }
    }

    /// Leaves tree `n`: closes its scope, or, after an enabling import, enables the statements
    /// that follow it.
    pub fn leave(&mut self, tpd: &Tpd, n: TNodeId) {
        if holds_statements(tpd, n) {
            self.enclosing.pop();
        } else if self.enabling.contains(&n)
            && let Some(current) = self.enclosing.last_mut()
        {
            *current = true;
        }
    }

    /// Whether an enabling import came before in the current statements or enclosing ones.
    pub fn enabled(&self) -> bool {
        self.enclosing.contains(&true)
    }

    /// Whether an enabling import came before in statements enclosing the current ones.
    pub fn enabled_outside(&self) -> bool {
        self.enclosing.split_last().is_some_and(|(_, outer)| outer.contains(&true))
    }
}

fn holds_statements(tpd: &Tpd, n: TNodeId) -> bool {
    matches!(tpd.tree(n), T::PackageDef { .. } | T::Template { .. } | T::Block { .. })
}
