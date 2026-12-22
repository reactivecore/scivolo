// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//! The pattern variables not reported for their names (dotty's `nowarner`, `prepareForMatch`,
//! `allowVariableBindings`).

use super::CheckUnused;
use crate::Typer;
use crate::tpd::{List, TNodeId, Tree as T};
use syntax::ast::flags as f;
use tasty::SymbolId;

impl CheckUnused {
    /// Quiets each variable of pattern `pat` that an extractor of a case class binds to the name of
    /// the case class's parameter at its place, as `x` in `case Point(x, _)`.
    pub fn quiet_canonical_binds(&mut self, typer: &mut Typer, pat: TNodeId) {
        for t in typer.tpd.subtrees(pat) {
            let T::UnApply { patterns, .. } = *typer.tpd.tree(t) else { continue };
            let Some(tpe) = typer.tpd.get(t).tpe else { continue };
            let Some(class) = typer.u.class_symbol(tpe) else { continue };
            if !typer.u.symbol(class).is_case() {
                continue;
            }
            let names = case_param_names(typer, class);
            let args = typer.tpd.items(patterns).to_vec();
            for (name, arg) in names.iter().zip(args) {
                self.quiet_bind_named(typer, arg, name);
            }
        }
    }

    /// Quiets each variable a case of `cases` binds at its top to the name of `selector`, an
    /// identifier: `x` in `x match { case x @ Some(_) => }`.
    pub fn quiet_selector_binds(&mut self, typer: &mut Typer, selector: TNodeId, cases: List) {
        let T::Ident { name } = *typer.tpd.tree(selector) else { return };
        let name = typer.text(name.name).to_owned();
        for case in typer.tpd.items(cases).to_vec() {
            if let T::CaseDef { pat, .. } = *typer.tpd.tree(case) {
                self.quiet_bind_named(typer, pat, &name);
            }
        }
    }

    /// Quiets pattern `pat` if it binds a variable named `name`.
    fn quiet_bind_named(&mut self, typer: &mut Typer, pat: TNodeId, name: &str) {
        if let T::Bind { name: bound, .. } = *typer.tpd.tree(pat)
            && typer.text(bound.name) == name
        {
            self.quiet.insert(pat);
        }
    }
}

/// The names of the parameters of the first clause of case class `class`.
fn case_param_names(typer: &mut Typer, class: SymbolId) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for d in typer.u.decls(class).unwrap_or_default() {
        let sym = typer.u.symbol(d);
        let accessor = sym.is_case_accessor() || typer.syms.flags_of(d).is(f::CASE_ACCESSOR);
        if accessor && sym.is_term() && !names.contains(&sym.name) {
            names.push(sym.name.clone());
        }
    }
    names
}
