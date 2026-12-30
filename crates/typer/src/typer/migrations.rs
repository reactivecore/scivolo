// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Migrations.scala
//! Explicit arguments of implicit parameter clauses (dotty's `Migrations.contextBoundParams` and
//! `implicitParams`).

use super::{Refusal, Typer};
use syntax::ast::{Attrs, NodeId, Tree};
use syntax::config::Migration;
use tasty::{Kind, NameId, TypeId};

impl Typer<'_> {
    /// Reports type definition `id` if it is named `?`, which was the placeholder of the kind
    /// projector plugin (dotty's `kindProjectorQMark`).
    pub fn kind_projector_qmark(&mut self, id: NodeId) {
        let Tree::TypeDef { name, .. } = *self.ast.tree(id) else { return };
        if self.text(name.name) != "?" {
            return;
        }
        let owner = self.syms.by_tree.get(&id).and_then(|&s| self.u.symbol(s).owner);
        let in_param = owner.is_some_and(|o| self.u.symbol(o).kind == Kind::TypeParam);
        let addendum = if in_param { ", use `_` to denote a higher-kinded type parameter" } else { "" };
        let msg = format!("`?` is not a valid type name{addendum}");
        self.error_or_migration_warning(self.ast.span(id), msg, Migration::Scala2to3);
    }

    /// Checks arguments `args` of application `id` to a clause of `params`, implicit if
    /// `implicit`, `using` if `contextual`: implicit ones passed without `using`, to context
    /// bound parameters or others, reported as migrations.
    pub fn check_clause_args(
        &mut self,
        (id, args): (NodeId, &[NodeId]),
        params: &[(NameId, TypeId)],
        implicit: bool,
        contextual: bool,
    ) -> Result<(), Refusal> {
        let using = self.ast.attrs(id).contains(Attrs::USING_APPLY);
        if contextual && !using || using && !implicit {
            return Err(Refusal::gap("arguments not matching the clause's using"));
        }
        if !implicit || using {
            return Ok(());
        }
        if params
            .first()
            .is_some_and(|&(n, _)| self.u.name(n).starts_with(names::name_kinds::CONTEXT_BOUND_PARAM))
        {
            self.context_bound_args(id, !args.is_empty());
        }
        let Some(span) = args.first().map(|&a| self.ast.span(a)).filter(|s| s.exists()) else {
            return Ok(());
        };
        let parens = self.ast.attrs(id).contains(Attrs::PAREN_ARGS);
        let rewrite = if parens { self.rewrite_notice("This code", "3.7-migration") } else { String::new() };
        let msg = format!(
            "Implicit parameters should be provided with a `using` clause.{rewrite}\nTo disable the warning, \
             please use the following option:\n  \"-Wconf:msg=Implicit parameters should be provided with a \
             `using` clause:s\"\n"
        );
        self.error_or_migration_warning(span, msg, Migration::ImplicitParamsWithoutUsing);
        Ok(())
    }

    /// Reports application `id` passing arguments, if `has_args`, to context bound parameters
    /// without `using`, at its function (dotty's `contextBoundParams`).
    fn context_bound_args(&mut self, id: NodeId, has_args: bool) {
        let fun = match *self.ast.tree(id) {
            Tree::Apply { fun, .. } => fun,
            _ => id,
        };
        let rewrite =
            if has_args { self.rewrite_notice("This code", "3.4-migration") } else { String::new() };
        let msg = format!(
            "Context bounds will map to context parameters.\nA `using` clause is needed to pass explicit \
             arguments to them.{rewrite}"
        );
        self.error_or_migration_warning(self.ast.span(fun), msg, Migration::ExplicitContextBoundArgument);
    }
}
