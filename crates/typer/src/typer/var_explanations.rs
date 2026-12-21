// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/Message.scala
//! dotty's `where:` clause on the open type variables a message names by their type parameters.

use super::Typer;
use super::errors::WHERE;
use tasty::{ANY, NOTHING, SymbolId, Type, TypeId, TypeVars, VarId};

impl Typer<'_> {
    /// Determines dotty's `where:` clause on the open variables `vars`, each named by the type
    /// parameter it stands for and explained by its constraint, as `P is a type variable with
    /// constraint <: Product` (dotty's `Seen.explanations`), with its trailing line break; `None`
    /// for two variables of one name, equal bounds or bounds not shown as dotty shows them.
    pub fn where_clause(&mut self, vars: &[(VarId, SymbolId)]) -> Option<String> {
        let mut parts: Vec<(String, String)> = Vec::new();
        for &(v, p) in vars {
            let name = self.u.symbol(p).name.clone();
            if parts.iter().any(|(n, _)| *n == name) {
                return None;
            }
            let (lo, hi) = self.constraint.bounds(v);
            let constraint = match (self.bound_text(lo, NOTHING, ">:")?, self.bound_text(hi, ANY, "<:")?) {
                _ if lo == hi => return None,
                (lo, hi) if lo.is_empty() && hi.is_empty() => String::new(),
                (lo, hi) if lo.is_empty() || hi.is_empty() => format!(" with constraint {lo}{hi}"),
                (lo, hi) => format!(" with constraint {lo} and {hi}"),
            };
            parts.push((name, format!("is a type variable{constraint}")));
        }
        parts.sort();
        let width = parts.iter().map(|(n, _)| n.chars().count()).max()?;
        let lines: Vec<String> = parts.iter().map(|(n, e)| format!("{n:<width$} {e}")).collect();
        let indent = " ".repeat(WHERE.len());
        Some(format!("{WHERE}{}\n", lines.join(&format!("\n{indent}"))))
    }

    /// Replaces each open variable of `t` by the type parameter it stands for (dotty's printing of
    /// a `TypeVar` by its origin), with the variables replaced; `None` if one stands for none.
    pub fn vars_by_origins(&mut self, t: TypeId) -> Option<(TypeId, Vec<(VarId, SymbolId)>)> {
        let t = self.zonk(t);
        let mut named = Vec::new();
        for v in self.open_vars(t) {
            named.push((v, self.constraint.origin(v)?));
        }
        let shown = self.u.map_type(t, &mut |u, part| {
            let v = u.var(part)?;
            let &(_, p) = named.iter().find(|&&(w, _)| w == v)?;
            Some(u.intern_type(Type::Sym(None, p)))
        });
        Some((shown, named))
    }

    /// Bound `bound` of a type variable as dotty's `boundStr` shows it after `cmp`, empty for
    /// `default`; `None` for a bound with open variables or not shown as dotty shows it.
    fn bound_text(&mut self, bound: TypeId, default: TypeId, cmp: &str) -> Option<String> {
        if bound == default {
            return Some(String::new());
        }
        if !self.open_vars(bound).is_empty() {
            return None;
        }
        Some(format!("{cmp} {}", self.message_text(bound)?))
    }
}
