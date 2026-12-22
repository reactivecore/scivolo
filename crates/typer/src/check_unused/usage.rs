// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//! The references that use a definition, and the variables assigned (dotty's `refUsage`,
//! `prepareForAssign`, `transformApply`, `transformTypeApply`).

use super::members::user_symbol;
use super::prefixes::type_symbol;
use super::{CheckUnused, Scope};
use crate::Typer;
use crate::tpd::{List, TNodeId, Tree as T};
use names::nme;
use tasty::SymbolId;

impl CheckUnused {
    /// Records what tree `t` uses but by name, the variable it assigns, the pattern variable it
    /// binds and the pattern variables and self definition it quiets.
    pub fn record(&mut self, typer: &mut Typer, t: TNodeId) {
        match *typer.tpd.tree(t) {
            T::Apply { fun, args } => {
                if !self.comparison(typer, fun, args) {
                    self.application(typer, t);
                }
            }
            T::TypeApply { .. } => self.application(typer, t),
            T::Assign { lhs, .. } => self.assignment(typer, lhs),
            T::Bind { .. } => {
                if let Some(s) = typer.tpd.sym(t) {
                    self.register_bind(typer, t, s);
                }
            }
            T::CaseDef { pat, .. } => self.quiet_canonical_binds(typer, pat),
            T::Match { selector: Some(selector), cases, .. } => {
                self.quiet_selector_binds(typer, selector, cases)
            }
            T::Template { self_: Some(s), .. } => {
                self.quiet.insert(s);
            }
            _ => {}
        }
    }

    /// Resolves the `CanEqual` of comparison `fun(args)`, `left == right` or `left != right`;
    /// whether it is one.
    fn comparison(&mut self, typer: &mut Typer, fun: TNodeId, args: List) -> bool {
        let T::Select { qualifier, name } = *typer.tpd.tree(fun) else { return false };
        let [right] = *typer.tpd.items(args) else { return false };
        if !matches!(typer.text(name.name), nme::EQ | nme::NE) {
            return false;
        }
        if let (Some(left), Some(right)) = (typer.tpd.get(qualifier).tpe, typer.tpd.get(right).tpe) {
            self.resolve_can_equal(typer, left, right);
        }
        true
    }

    /// Records a use of `sym` unless a definition around the reference is `sym` itself, or, of a
    /// case class, a synthetic member of its companion (dotty's `refUsage`).
    pub fn ref_usage(&mut self, typer: &mut Typer, sym: SymbolId) {
        if self.refs.contains(&sym) {
            return;
        }
        let is_case_class = typer.u.is_class(sym) && typer.u.symbol(sym).is_case();
        let companion = match is_case_class {
            true => typer.u.companion_module(sym).and_then(|m| typer.u.module_class(m)),
            false => None,
        };
        let enclosed = self.scopes.iter().any(|s| match *s {
            Scope::Owner(o) => {
                o == sym
                    || companion.is_some()
                        && typer.u.symbol(o).is_synthetic()
                        && typer.u.symbol(o).owner == companion
            }
            Scope::Import(_) => false,
        });
        if !enclosed {
            self.refs.insert(sym);
        }
    }

    /// Whether `sym`, as a reference resolves it, is a definition around the reference.
    pub fn is_enclosing(&self, typer: &mut Typer, sym: SymbolId) -> bool {
        if typer.u.symbol(sym).is_package() {
            return false;
        }
        let owners: Vec<SymbolId> = self
            .scopes
            .iter()
            .filter_map(|s| if let Scope::Owner(o) = *s { Some(o) } else { None })
            .collect();
        owners.into_iter().any(|o| user_symbol(typer, o) == sym)
    }

    /// Records the variable assignment `lhs = ...` sets; `lhs` does not read it.
    pub fn assignment(&mut self, typer: &mut Typer, lhs: TNodeId) {
        let Some(sym) = typer.tpd.sym(lhs) else { return };
        self.assigned.insert(sym);
        self.targets.insert(lhs);
    }

    /// Records a use of the class an application results in, of the class a constructor's type
    /// application makes (dotty's `transformApply`, `transformTypeApply`).
    pub fn application(&mut self, typer: &mut Typer, t: TNodeId) {
        let node = typer.tpd.get(t);
        let (tpe, sym) = (node.tpe, node.sym);
        let used = match typer.tpd.tree(t) {
            T::TypeApply { .. } => {
                sym.filter(|&s| typer.u.is_constructor(s)).and_then(|s| typer.u.symbol(s).owner)
            }
            _ => tpe.and_then(|t| type_symbol(typer, t)),
        };
        if let Some(s) = used {
            self.ref_usage(typer, s);
        }
    }
}
