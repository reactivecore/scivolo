//! Closure parameters whose types do not rest on what the typer infers.

use super::Typer;
use crate::ctx::Ctx;
use syntax::ast::{List, NodeId, Tree};
use tasty::{Binding, SymbolId, TypeId};

/// Where a closure parameter is defined: its closure, its tree and position, and the context the
/// closure is typed in.
#[derive(Clone, Copy)]
pub struct ClosureParam {
    pub closure: NodeId,
    pub param: NodeId,
    pub index: usize,
    pub ctx: Ctx,
}

impl Typer<'_> {
    /// Whether closure parameter `s` has a written type, or the type the only method a call
    /// `m(.., x => .., ..)` may call declares for it: `js` in `json { js => .. }` for
    /// `def json[T](f: JsonFacade => T)`.
    pub fn closure_param_settled(&mut self, s: SymbolId) -> bool {
        let Some(&site) = self.syms.closure_params.get(&s) else { return false };
        if let Tree::ValDef { tpt, .. } = *self.ast.tree(site.param)
            && !self.is_inferred_tpt(tpt)
        {
            return true;
        }

        let Some((fun, args, arg)) = self.enclosing_call(site.closure) else { return false };
        let info = self.u.info(s);
        let arity = self.ast.items(args).len();
        self.plain_callee(fun, &[args], false, None, site.ctx, &mut |t, m| {
            t.declared_function_param(m, arity, arg, site.index) == Some(info)
        })
    }

    /// Finds the call `fun(args)` of the unit that takes `closure`, in parentheses or braces, as
    /// an argument, with its position.
    fn enclosing_call(&self, closure: NodeId) -> Option<(NodeId, List, usize)> {
        let mut path = Vec::new();
        super::mismatch_context::node_path(self.ast, self.unit, self.ast.span(closure), &mut path);
        let at = path.iter().rposition(|&n| n == closure)?;
        let mut child = closure;
        for &parent in path[..at].iter().rev() {
            match *self.ast.tree(parent) {
                Tree::Parens { t } if t == child => child = parent,
                Tree::Block { stats, expr: Some(e) } if e == child && self.ast.items(stats).is_empty() => {
                    child = parent
                }
                Tree::Apply { fun, args } => {
                    let i = self.ast.items(args).iter().position(|&a| a == child)?;
                    return Some((fun, args, i));
                }
                _ => return None,
            }
        }
        None
    }

    /// Determines the type method `m` declares for parameter `param` of the function it takes as
    /// argument `arg` of its one explicit clause of `arity` parameters.
    fn declared_function_param(
        &mut self,
        m: SymbolId,
        arity: usize,
        arg: usize,
        param: usize,
    ) -> Option<TypeId> {
        self.complete(m);
        let info = self.u.info(m);
        let info = self.u.strip_poly(info);
        let Binding { params, implicit: false, .. } = self.u.method(info)? else { return None };
        if params.len() != arity {
            return None;
        }
        let formal = self.u.dealias(params[arg].1);
        if !self.types().is_function_type(formal) {
            return None;
        }
        let (_, args) = self.u.applied(formal)?;
        args.get(param).copied().filter(|_| param + 1 < args.len())
    }
}
