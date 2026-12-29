// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Implicit clauses whose missing arguments are left to defaults (the fallback of dotty's
//! `addImplicitArgs` in `adaptNoArgsImplicitMethod`).

use super::super::super::{Refusal, Typer, state::TyperMark};
use super::super::misfits::NOT_FOUND;
use super::super::search::AMBIGUOUS;
use super::super::synthesis::SYNTHESIZED;
use super::ImplicitClause;
use crate::constraint::attempt::Attempt;
use crate::tpd::TNodeId;
use syntax::ast::{Attrs, NodeId, TName, Tree};
use tasty::{Type, TypeId, TypeVars};

impl ImplicitClause {
    /// Whether the failed search `arg` for parameter `i` of type `formal` may succeed once the
    /// call the tree is the qualifier or the function of constrains its type variables: if it is
    /// ambiguous, or `formal` is not fully defined and has no default (dotty's
    /// `canProfitFromMoreConstraints`).
    pub fn may_profit_from_constraints(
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

    /// Whether parameter `n` of type `formal` may take its default argument when no implicit is
    /// found, as `(using o: Options = Options())`, `(using c: Conversion[T, U] | Null = null)`
    /// and `(using n: => Int = 4)` do, also while type variables of `formal` are open, unless `formal`
    /// is a type the compiler synthesizes, such as `ClassTag[T]`.
    pub fn defaultable(&self, t: &mut Typer<'_>, n: usize, formal: TypeId) -> bool {
        let Some(m) = self.meth else { return false };
        let formal = match *t.u.ty(formal) {
            Type::ByName(underlying) => underlying,
            _ => formal,
        };
        let stripped = t.types().strip_null(formal);
        let dealiased = t.u.dealias(stripped);
        let class = t.types().direct_class(dealiased);
        let synthesized = class.is_some_and(|c| SYNTHESIZED.contains(&t.u.full_name(c).as_str()));
        !synthesized && t.may_default(self.tree, m, n)
    }

    /// Determines the type of the default argument of parameter `n`, whose declared type is `param`,
    /// for the types of later parameters that refer to it; `param` where none does.
    pub fn default_type(&self, t: &mut Typer<'_>, n: usize, param: TypeId) -> Result<TypeId, Refusal> {
        let later: Vec<TypeId> = self.params[n + 1..].iter().map(|&(_, p)| p).collect();
        let Some(meth) = self.meth else { return Ok(param) };
        if !later.into_iter().any(|p| self.mentions_params(t, p)) {
            return Ok(param);
        }
        let arg = t.default_arg(self.tree, (meth, n), true, self.ctx)?;
        Ok(t.tpd.tpe(arg))
    }

    /// Types the tree applied anew to the clause, the arguments `found` passed by name and the
    /// others left to their defaults, as `f(using a = x)`.
    pub fn with_defaults(&self, t: &mut Typer<'_>, found: &[Option<TNodeId>]) -> TNodeId {
        let span = t.tpd.span(self.tree);
        let mut named: Vec<NodeId> = Vec::new();
        for (&n, &arg) in self.names.iter().zip(found) {
            let Some(arg) = arg else { continue };
            let arg = t.spliced(arg);
            let n = t.u.name(n).to_owned();
            let name = TName { name: t.name(&n), is_type: false };
            let node = t.ast.node(Tree::NamedArg { name, arg });
            t.ast.with_span(node, t.ast.span(arg));
            named.push(node);
        }
        let fun = t.spliced(self.tree);
        let args = t.ast.list(&named);
        let app = t.ast.node(Tree::Apply { fun, args });
        t.ast.with_span(app, span);
        t.ast.add_attrs(app, Attrs::USING_APPLY);
        t.typed(app, self.pt, self.ctx)
    }
}

/// Undoes what the searches of the arguments `found` changed since `before` (dotty's `resetTo`);
/// nothing if one of them has a type variable of its own left.
pub fn reset_but_args(t: &mut Typer<'_>, before: TyperMark, found: &[Option<TNodeId>]) {
    let start = before.constraint;
    let open = found.iter().flatten().any(|&a| has_pending_since(t, a, start));
    if open || before.reports.recorded(t) {
        return before.commit();
    }
    let now = t.constraint.attempt();
    t.constraint.keep_instances((start, now));
    before.abandon(t);
}

/// Tells whether the type of a tree in `tree` has a type variable made since `start` without an
/// instance.
fn has_pending_since(t: &mut Typer<'_>, tree: TNodeId, start: Attempt) -> bool {
    t.tpd.subtrees(tree).into_iter().any(|n| {
        let Some(tpe) = t.tpd.get(n).tpe else { return false };
        let tpe = t.zonk(tpe);
        let pending = |v| t.constraint.made_since(start, v) && t.constraint.instance(v).is_none();
        t.u.any_part(tpe, &mut |u, part| u.var(part).is_some_and(pending))
    })
}
