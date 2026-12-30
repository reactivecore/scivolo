//! Views on the qualifier of a call with a named argument its members have no parameter for.

use super::super::super::{Pt, Typer};
use super::qualifier::QualifierView;
use super::{Goal, Viewed};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::NodeId;
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Finds how selection `qual.name` is retried where none of `syms`, the members of `prefix`, has
    /// parameters for the named arguments of call `pt`, as `f.copy(arguments = a)` where `copy` of
    /// `f` has no parameter `arguments`: as a call of the extension methods in scope if one takes
    /// `qual`, else on `qual` converted to have a member `name` that applies to them, or, where the
    /// types of the arguments are unknown, has parameters of their names; `None` if the call is not
    /// tried again (`is_call_retried`) or no view leads to such a member.
    pub fn named_args_view(
        &mut self,
        qual: TNodeId,
        (prefix, syms): (TypeId, &[SymbolId]),
        name: &str,
        pt: Pt,
        ctx: Ctx,
    ) -> Option<QualifierView> {
        let Pt::Fun(proto) = pt else { return None };
        let args: Vec<NodeId> = self.protos[proto].args.clone();
        let named: Vec<String> = args.iter().filter_map(|&a| self.arg_name(a)).collect();
        if named.is_empty() || name == names::nme::CONSTRUCTOR || !self.is_call_retried((prefix, syms), proto)
        {
            return None;
        }
        if syms.iter().any(|&s| self.has_params_named(prefix, s, &named) != Some(false)) {
            return None;
        }
        if self.extension_visible(name, ctx) && !self.extensions_reject(qual, name, Pt::Any, ctx) {
            return Some(QualifierView::Extension);
        }
        if let Some(types) = self.explored_arg_types(proto) {
            return self.converted_for(qual, name, (proto, true), (&types, false), ctx);
        }
        let Ok(Some(Viewed::Converted(q))) = self.viewed(qual, Goal::Member(name), ctx) else { return None };

        let tpe = self.tpd.tpe(q);
        let members = self.type_members(tpe, name);
        let fits = members.iter().any(|&s| self.has_params_named(tpe, s, &named) == Some(true));
        fits.then_some(QualifierView::Converted(q))
    }

    /// Tells whether the call of `f` with a named argument no parameter takes may be typed on its
    /// qualifier viewed, as `l.m(q = 3)` with an extension `m(q: Int)` beside the member
    /// `m(x: Int)`: an extension `m` is visible, or a view of the qualifier gives a member or an
    /// extension `m`; not with explicit type arguments (dotty's `tryInsertImplicitOnQualifier`).
    pub fn named_args_may_view(&mut self, f: TNodeId, ctx: Ctx) -> bool {
        let fun = match *self.tpd.tree(f) {
            T::TypeApply { fun, args } => {
                let args = self.tpd.items(args);
                if !args.iter().all(|&a| matches!(self.tpd.tree(a), T::TypeTree { inferred: true })) {
                    return false;
                }
                fun
            }
            _ => f,
        };
        let T::Select { qualifier, name, .. } = *self.tpd.tree(fun) else { return false };
        let name = self.names.text(name.name).to_owned();
        if self.extension_visible(&name, ctx) {
            return true;
        }
        let (viewed, _) = self.speculatively(|t| t.viewed(qualifier, Goal::Member(&name), ctx));
        !matches!(viewed, Ok(None))
    }

    /// Tells whether the first clause of method `s` of `prefix` has a parameter for each of
    /// `names`; `None` if `s` is no method, whose result may take them, or its first clause is a
    /// `using` or `implicit` one.
    fn has_params_named(&mut self, prefix: TypeId, s: SymbolId, names: &[String]) -> Option<bool> {
        let tpe = self.u.intern_type(Type::Sym(Some(prefix), s));
        let info = self.method_info(tpe)?;
        let info = self.u.poly(info).map_or(info, |p| p.result);
        let method = self.u.method(info).filter(|m| !m.implicit && !m.contextual)?;
        let params = method.names();
        let params: Vec<&str> = params.into_iter().map(|n| self.u.name(n)).collect();
        Some(names.iter().all(|n| params.contains(&n.as_str())))
    }
}
