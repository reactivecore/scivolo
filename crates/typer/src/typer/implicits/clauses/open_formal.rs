// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/Message.scala
//! Missing implicit arguments whose type has open type variables, reported with dotty's
//! `where:` clause on them.

use super::super::super::Typer;
use super::super::unsettled::var_upper_bound;
use super::ImplicitClause;
use super::found_args::FailedTree;
use crate::tpd::Tree as T;
use tasty::{ANY, SymbolId, Type, TypeId, Universe, VarId};

/// A type with open type variables of a method's type parameters replaced.
pub struct NamedVars {
    /// The type with each such variable replaced by `Any`.
    pub checked: TypeId,
    /// The type with each such variable replaced by its type parameter.
    pub shown: TypeId,
}

impl ImplicitClause {
    /// Words that no implicit argument was found for parameter `param` of type `formal`, which has
    /// open type variables of the method's type parameters, as `Conversion[UC, P]` for
    /// `def tw[T, P <: Product](pure: T)(using conv: Conversion[T, P])` applied to a `UC`, with
    /// dotty's `where:` clause, or by an `implicitNotFound` message, which shows none of them;
    /// with the `I found:` note of the one candidate for the upper bound the search looks for,
    /// as `Show.l[Plain](/* missing */summon[Show[Plain]])` for `T <: Show[List[Plain]]`; `None`
    /// where dotty may show a variable otherwise.
    pub fn open_unsupplied(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<String> {
        let vars = t.open_vars(formal);
        let clause = self.where_clause(t, &vars)?;
        let place = self.place(t, param)?;
        let mut default = false;
        let text = self.not_found_text_shown(t, (param, &place), formal, |t| {
            default = true;
            self.open_formal_text(t, formal)
        })?;
        if !default {
            return Some(text);
        }
        Some(match self.bound_failure(t, formal) {
            Some(f) => format!("{text}.\nI found:\n\n    {}\n\nBut {}\n\n{clause}.", f.shown(), f.reason),
            None => format!("{text}\n\n{clause}"),
        })
    }

    /// The one candidate for the upper bound of open `formal` the search looks for
    /// (`var_upper_bound`), applied to its implicit arguments, one of which fails.
    fn bound_failure(&self, t: &mut Typer<'_>, formal: TypeId) -> Option<FailedTree> {
        let bound = var_upper_bound(&mut t.types(), formal).filter(|&b| t.is_fully_defined(b))?;
        let s = self.one_candidate(t, bound)?;
        self.failed_tree(t, s, bound)
    }

    /// `formal` as dotty's message shows it, its open type variables of the method's type
    /// parameters by those parameters' names: `Conversion[qq.UC, P]`.
    fn open_formal_text(&self, t: &mut Typer<'_>, formal: TypeId) -> Option<String> {
        let named = self.named_vars(t, formal)?;
        t.message_text(named.checked)?;
        Some(t.u.show_user(named.shown)).filter(|text| !text.contains(['<', '?']))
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

    /// dotty's `where:` clause on the open variables `vars` (`Typer::where_clause`), each named by
    /// the type parameter of the call it instantiates; `None` for a variable of no type parameter.
    fn where_clause(&self, t: &mut Typer<'_>, vars: &[VarId]) -> Option<String> {
        let targs = self.type_args(t)?;
        let mut named = Vec::new();
        for &v in vars {
            let &(_, p) = targs.iter().find(|&&(a, _)| t.u.var(a) == Some(v))?;
            named.push((v, p));
        }
        t.where_clause(&named)
    }
}
