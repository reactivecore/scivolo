// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//! The pattern variables not reported for their names (dotty's `nowarner`, `prepareForMatch`,
//! `allowVariableBindings`).

use super::CheckUnused;
use crate::Typer;
use crate::tpd::{List, TNodeId, Tree as T};
use names::nme;
use syntax::ast::flags as f;
use tasty::SymbolId;

/// The object of the tuple cons extractor `*:`.
const PAIR: &str = "scala.*:";

impl CheckUnused {
    /// Quiets each variable of pattern `pat` that an extractor binds to its canonical name at its
    /// place: of a case class the name of its parameter, as `x` in `case Point(x, _)`; of `*:` the
    /// lower-cased name of the type parameter, as `h` and `t` in `case h *: t`.
    pub fn quiet_canonical_binds(&mut self, typer: &mut Typer, pat: TNodeId) {
        for t in typer.tpd.subtrees(pat) {
            let T::UnApply { fun, patterns, .. } = *typer.tpd.tree(t) else { continue };
            let Some(tpe) = typer.tpd.get(t).tpe else { continue };
            let class = typer.u.class_symbol(tpe);
            let names = match class {
                Some(c) if typer.u.symbol(c).is_case() => case_param_names(typer, c),
                _ => pair_param_names(typer, fun),
            };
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

/// The lower-cased names of the type parameters of extractor `fun` if it is `*:.unapply`, else
/// none.
fn pair_param_names(typer: &mut Typer, fun: TNodeId) -> Vec<String> {
    let fun = match *typer.tpd.tree(fun) {
        T::TypeApply { fun, .. } => fun,
        _ => fun,
    };
    let Some(m) = typer.tpd.sym(fun) else { return Vec::new() };
    let owner = typer.u.symbol(m).owner;
    let of_pair = owner.is_some_and(|o| typer.u.full_name(o).trim_end_matches('$') == PAIR);
    if typer.u.symbol(m).name != nme::UNAPPLY || !of_pair {
        return Vec::new();
    }
    let info = typer.u.info(m);
    let Some(poly) = typer.u.poly(info) else { return Vec::new() };
    poly.names().into_iter().map(|n| typer.u.name(n).to_lowercase()).collect()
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
