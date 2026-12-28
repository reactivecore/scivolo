// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//   compiler/src/dotty/tools/dotc/typer/Applications.scala

mod deepen;
mod defaults;
mod failed_expansions;
mod found_args;
mod found_candidate;
mod found_tree;
mod laid_text;
mod largest_failure;
mod missing_given;
mod not_found;
mod open_formal;
mod places;
mod unsynthesized;
mod user_text;

pub use deepen::SelectionProto;
pub use failed_expansions::summoned_expansion_failure_text;
pub use not_found::summoned_not_found_text;
pub use unsynthesized::summoned_unsynthesized_text;

use super::super::dependent_params::{applied_result, mentions_clause_params};
use super::super::{Pt, Refusal, Typer};
use super::misfits::{NOT_FOUND, OTHER_ELEMENTS};
use super::search::AMBIGUOUS;
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::Span;
use tasty::{Binder, Binding, NameId, SymbolId, TypeId};

/// The refusal of a search that finds nothing for a type `has_unevaluated_op` tells of.
const UNEVALUATED: Refusal = Refusal::gap("implicit argument of a compile-time operation type");

/// The application of one implicit parameter clause of a tree to the arguments the searches find
/// for it, as `summon[Ordering[Int]]` gets `(using Ordering.Int)` (dotty's `addImplicitArgs` in
/// `adaptNoArgsImplicitMethod`).
pub struct ImplicitClause {
    /// The tree whose first parameter clause is implicit.
    tree: TNodeId,
    /// The method the tree refers to, if any.
    meth: Option<SymbolId>,
    /// The binder its parameter types refer to the parameters by.
    binder: Binder,
    /// The parameters of the clause, by name and type.
    params: Vec<(NameId, TypeId)>,
    /// The names of `params`.
    names: Vec<NameId>,
    /// The type after the clause, referring to its parameters.
    result: TypeId,
    /// Where the arguments are searched.
    at: Span,
    /// Where the application is placed.
    span: Span,
    /// The context the arguments are searched and typed in.
    ctx: Ctx,
    /// How deep the searches nest in implicit arguments of implicit arguments.
    depth: u32,
    /// What the application is adapted to when arguments are left to their defaults.
    pt: Pt,
}

impl Typer<'_> {
    /// Applies `tree` to the arguments of its leading implicit clauses, searched at the first of
    /// `spans` and applied at the second, as `f` becomes `f(using a)(using b)`.
    pub fn with_implicit_args(
        &mut self,
        mut tree: TNodeId,
        spans: (Span, Span),
        ctx: Ctx,
        depth: u32,
    ) -> Result<TNodeId, Refusal> {
        while let Some(clause) = ImplicitClause::of(self, tree, spans, ctx, depth) {
            tree = clause.applied(self)?;
        }
        Ok(tree)
    }

    /// Applies `tree`, a method reference such as `summon[Ordering[Int]]`, to the arguments of its
    /// first clause if that is implicit, searched in `ctx` after the type variables of its
    /// parameter types are instantiated; a block's definitions stay around the application.
    /// Arguments left to their defaults are applied to `tree` adapted to `pt`. For a candidate the
    /// searches are nested in that of the candidate.
    pub fn implicit_clause_applied(&mut self, tree: TNodeId, pt: Pt, ctx: Ctx) -> Result<TNodeId, Refusal> {
        if let T::Block { stats, expr } = *self.tpd.tree(tree) {
            let mut stats = self.tpd.items(stats).to_vec();
            let mut applied = self.implicit_clause_applied(expr, pt, ctx)?;
            if let T::Block { stats: inner, expr } = *self.tpd.tree(applied) {
                stats.extend_from_slice(self.tpd.items(inner));
                applied = expr;
            }
            if applied != expr {
                self.tpd.get_mut(applied).span = self.tpd.span(applied).to_synthetic();
            }
            return Ok(self.wrap_defs(stats, applied));
        }
        let tpe = self.tpd.tpe(tree);
        let info = self.method_info(tpe).unwrap_or(tpe);
        let Some(Binding { params, implicit: true, .. }) = self.u.method(info) else {
            return Ok(tree);
        };
        let formals: Vec<TypeId> = params.iter().map(|&(_, p)| p).collect();
        self.instantiate_param_vars(tree, &formals)?;
        let args_ctx = self.implicit_args_ctx(tree, ctx);
        let span = self.tpd.span(tree);
        let depth = if ctx.mode.is(Mode::CANDIDATE) { self.history.open.len() as u32 } else { 0 };
        match ImplicitClause::of(self, tree, (span.end_pos(), span.to_synthetic()), args_ctx, depth) {
            Some(clause) => ImplicitClause { pt, ..clause }.applied(self),
            None => Ok(tree),
        }
    }
}

impl ImplicitClause {
    /// Prepares the application of the first parameter clause of `tree`, searched at the first of
    /// `spans` and applied at the second; `None` if that clause is not implicit.
    fn of(t: &mut Typer<'_>, tree: TNodeId, (at, span): (Span, Span), ctx: Ctx, depth: u32) -> Option<Self> {
        let tpe = t.tpd.tpe(tree);
        let info = t.method_info(tpe).unwrap_or(tpe);
        let m = t.u.method(info).filter(|m| m.implicit)?;
        let (binder, params, result) = (m.binder, m.params.to_vec(), m.result);
        let names = params.iter().map(|&(n, _)| n).collect();
        let meth = t.tpd.sym(t.tpd.meth_part(tree));
        Some(ImplicitClause { tree, meth, binder, params, names, result, at, span, ctx, depth, pt: Pt::Any })
    }

    /// Applies the tree to an argument per parameter: the one found, else its default; an error
    /// tree where the search of an argument, outside any other, finds none or several. Fails
    /// where a search meets a construct outside the subset, where it finds none for a type the
    /// typer does not evaluate (`has_unevaluated_op`), and for a missing or ambiguous
    /// argument while another search is open, whose candidate then does not fit.
    fn applied(self, t: &mut Typer<'_>) -> Result<TNodeId, Refusal> {
        let mut found: Vec<Option<TNodeId>> = Vec::new();
        let mut ambiguous = false;
        for (i, &(name, p)) in self.params.iter().enumerate() {
            if ambiguous && self.mentions_params(t, p) {
                break;
            }
            if found.contains(&None) && self.mentions_params(t, p) {
                return Err(Refusal::gap("implicit parameter depending on a defaulted one"));
            }
            let before: Vec<TypeId> = found.iter().flatten().map(|&a| t.tpd.tpe(a)).collect();
            let formal = self.substituted(t, p, &before);
            let mut arg = t.implicit_arg(formal, self.at, self.ctx, self.depth);
            if self.may_profit_from_constraints(t, &arg, i, formal)
                && (t.deepened_selection(self.tree, self.result) || t.deepened_call(self.tree, self.pt))
            {
                arg = t.implicit_arg(formal, self.at, self.ctx, self.depth);
            }
            match arg {
                Err(NOT_FOUND) if self.defaultable(t, i, formal) => found.push(None),
                Err(NOT_FOUND)
                    if self.depth > 0 && self.meth.is_some_and(|m| t.may_default(self.tree, m, i)) =>
                {
                    return Err(Refusal::gap("nested implicit argument left to its default"));
                }
                Err(AMBIGUOUS) if self.depth > 0 => ambiguous = true,
                Err(what @ (NOT_FOUND | AMBIGUOUS | OTHER_ELEMENTS))
                    if self.depth == 0 && t.history.is_outermost() =>
                {
                    let name = t.u.name(name).to_owned();
                    return match what {
                        AMBIGUOUS => Ok(self.ambiguous(t, &name, formal)),
                        OTHER_ELEMENTS => self.mismatched_mirror(t),
                        _ if t.has_unevaluated_op(formal) => Err(UNEVALUATED),
                        _ => Ok(self.unsupplied(t, &name, formal)),
                    };
                }
                arg => found.push(Some(arg?)),
            }
        }
        if ambiguous {
            return Err(AMBIGUOUS);
        }
        if found.contains(&None) {
            return Ok(self.with_defaults(t, &found));
        }
        let args: Vec<TNodeId> = found.into_iter().flatten().collect();
        let arg_types: Vec<TypeId> = args.iter().map(|&a| t.tpd.tpe(a)).collect();
        let result = t.types().without_false_deps_in(self.result, (self.binder, &self.params), self.meth);
        let result = self.substituted(t, result, &arg_types);
        Ok(t.build().apply(self.tree, &args, result, self.span))
    }

    /// Whether the failed search `arg` for parameter `i` of type `formal` may succeed once the
    /// call the tree is the qualifier or the function of constrains its type variables: if it is
    /// ambiguous, or `formal` is not fully defined and has no default (dotty's
    /// `canProfitFromMoreConstraints`).
    fn may_profit_from_constraints(
        &self,
        t: &mut Typer<'_>,
        arg: &Result<TNodeId, Refusal>,
        i: usize,
        formal: TypeId,
    ) -> bool {
        self.depth == 0
            && match *arg {
                Err(AMBIGUOUS) => true,
                Err(NOT_FOUND) => !t.is_fully_defined(formal) && !self.defaultable(t, i, formal),
                _ => false,
            }
    }

    /// Whether `tpe` refers to a parameter of the clause.
    fn mentions_params(&self, t: &mut Typer<'_>, tpe: TypeId) -> bool {
        mentions_clause_params(t.u, tpe, (self.binder, &self.names), self.meth)
    }

    /// `tpe` with the argument types `args` substituted for the first parameters of the clause.
    fn substituted(&self, t: &mut Typer<'_>, tpe: TypeId, args: &[TypeId]) -> TypeId {
        applied_result(t.u, tpe, (self.binder, &self.names), self.meth, args)
    }
}
