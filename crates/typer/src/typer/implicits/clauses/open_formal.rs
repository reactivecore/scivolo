// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/Message.scala
//! Missing implicit arguments whose type has open type variables, reported with dotty's
//! `where:` clause on them.

use super::super::super::{Typer, errors};
use super::ImplicitClause;
use crate::tpd::{TNodeId, Tree as T};
use tasty::{ANY, NOTHING, SymbolId, Type, TypeId, TypeVars, Universe, VarId};

/// The text after which dotty lists the type variables of a message.
const WHERE: &str = "where:    ";

/// A type with open type variables of a method's type parameters replaced.
pub struct NamedVars {
    /// The type with each such variable replaced by `Any`.
    pub checked: TypeId,
    /// The type with each such variable replaced by its type parameter.
    pub shown: TypeId,
}

impl ImplicitClause {
    /// Reports that no implicit argument was found for parameter `param` of type `formal`, which
    /// has open type variables of the method's type parameters, as `Conversion[UC, P]` for
    /// `def tw[T, P <: Product](pure: T)(using conv: Conversion[T, P])` applied to a `UC`, with
    /// dotty's `where:` clause, and returns an error tree; `None` where an implicit may supply
    /// it, `implicitNotFound` gives the message or dotty may show a variable otherwise.
    pub fn open_unsupplied(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<TNodeId> {
        let vars = t.open_vars(formal);
        if vars.is_empty() || !t.unsuppliable_open(formal, (self.meth, self.tree), self.ctx) {
            return None;
        }
        let clause = self.where_clause(t, &vars)?;
        let place = self.place(t, param)?;
        let mut default = false;
        let text = self.not_found_text_shown(t, (param, &place), formal, |t| {
            default = true;
            self.open_formal_text(t, formal)
        })?;
        if !default {
            return None;
        }
        self.reported(t, errors::missing_implicit(format!("{text}\n\n{clause}")))
    }

    /// `formal` as dotty's message shows it, its open type variables of the method's type
    /// parameters by those parameters' names: `Conversion[qq.UC, P]`.
    fn open_formal_text(&self, t: &mut Typer<'_>, formal: TypeId) -> Option<String> {
        let named = self.named_vars(t, formal)?;
        t.message_text(named.checked)?;
        Some(t.u.show_message(named.shown)).filter(|text| !text.contains(['<', '?']))
    }

    /// Replaces the open type variables of the method's type parameters in `formal`, zonked;
    /// `None` if another variable stays open.
    pub fn named_vars(&self, t: &mut Typer<'_>, formal: TypeId) -> Option<NamedVars> {
        let formal = t.types().zonk(formal);
        let targs = self.type_args(t)?;
        let named = |u: &mut Universe, any: bool| {
            u.map_type(formal, &mut |u, part| {
                let &(_, p) = targs.iter().find(|&&(a, _)| a == part && u.var(a).is_some())?;
                Some(if any { ANY } else { u.intern_type(Type::Sym(None, p)) })
            })
        };
        let named = NamedVars { checked: named(t.u, true), shown: named(t.u, false) };
        t.open_vars(named.checked).is_empty().then_some(named)
    }

    /// The type arguments of the tree's method call, zonked, with the type parameters they
    /// instantiate.
    pub fn type_args(&self, t: &mut Typer<'_>) -> Option<Vec<(TypeId, SymbolId)>> {
        let fun = t.tpd.strip_apply(self.tree);
        let T::TypeApply { args, .. } = *t.tpd.tree(fun) else { return None };
        let targs: Vec<TypeId> = t.tpd.items(args).iter().map(|&a| t.tpd.tpe(a)).collect();
        let targs: Vec<TypeId> = targs.into_iter().map(|a| t.types().zonk(a)).collect();
        let tparams = t.u.type_params(self.meth?);
        (targs.len() == tparams.len()).then(|| targs.into_iter().zip(tparams).collect())
    }

    /// dotty's `where:` clause on the open variables `vars`, each named by the type parameter it
    /// instantiates and explained by its constraint, as `P is a type variable with constraint <:
    /// Product` (dotty's `Seen.explanations`); `None` for a variable of no type parameter, two of
    /// one name, equal bounds or bounds not shown as dotty shows them.
    fn where_clause(&self, t: &mut Typer<'_>, vars: &[VarId]) -> Option<String> {
        let targs = self.type_args(t)?;
        let mut parts: Vec<(String, String)> = Vec::new();
        for &v in vars {
            let &(_, p) = targs.iter().find(|&&(a, _)| t.u.var(a) == Some(v))?;
            let name = t.u.symbol(p).name.clone();
            if parts.iter().any(|(n, _)| *n == name) {
                return None;
            }
            let (lo, hi) = t.constraint.bounds(v);
            let constraint = match (bound_text(t, lo, NOTHING, ">:")?, bound_text(t, hi, ANY, "<:")?) {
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
}

/// Bound `bound` of a type variable as dotty's `boundStr` shows it after `cmp`, empty for
/// `default`; `None` for a bound with open variables or not shown as dotty shows it.
fn bound_text(t: &mut Typer<'_>, bound: TypeId, default: TypeId, cmp: &str) -> Option<String> {
    if bound == default {
        return Some(String::new());
    }
    if !t.open_vars(bound).is_empty() {
        return None;
    }
    Some(format!("{cmp} {}", t.message_text(bound)?))
}
