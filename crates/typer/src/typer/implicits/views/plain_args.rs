//! Arguments a view search types speculatively before the application types them: literals,
//! paths and the like, whose local definitions are entered anew when typed again.

use super::super::super::Typer;
use crate::ctx::Ctx;
use names::nme;
use syntax::ast::{Ast, NodeId, Tree};
use syntax::config::Features;
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// Finds the arguments of `proto` that `qualifier_view` checks `syms`, members `name` of
    /// `prefix`, against: `None` if it tries no view for them, as for a constructor, arguments
    /// typed before but not kept by a failed call to them, sequence arguments, arguments
    /// auto-tupled, or arguments not all literals or paths unless a failed call to `syms` may
    /// keep them typed, as the block in `1 + { val x = 5; x * big }`.
    pub fn viewed_args(
        &mut self,
        (prefix, syms): (TypeId, &[SymbolId]),
        name: &str,
        proto: usize,
        ctx: Ctx,
    ) -> Option<Vec<NodeId>> {
        let args = self.untupled_args(proto, syms).unwrap_or_else(|| self.protos[proto].args.clone());
        let p = &self.protos[proto];
        let kept = p.typed.is_some() && self.late_views.kept_args(proto);
        let keepable = args == p.args && (kept || p.typed.is_none() && self.args_keepable(proto));
        if name == nme::CONSTRUCTOR
            || (p.typed.is_some() && !kept)
            || args.iter().any(|&a| self.is_sequence_arg(a))
            || !(keepable || args.iter().all(|&a| is_plain_arg(self.ast, a)))
            || auto_tupled(self, (prefix, syms), args.len(), ctx)
        {
            return None;
        }
        Some(args)
    }

    /// Runs `f`, which types `args` speculatively, and forgets the definitions under `args` it
    /// entered, as `val y` in `(x: Int) => { val y = x; y }`, so that typing them again defines
    /// them anew.
    pub fn forgetting_definitions<T>(&mut self, args: &[NodeId], f: impl FnOnce(&mut Self) -> T) -> T {
        let fresh = self.undefined_trees(args);
        let result = f(self);
        self.forget_definitions(fresh);
        result
    }

    /// Finds the trees under `args` that define no symbol yet.
    pub fn undefined_trees(&self, args: &[NodeId]) -> Vec<NodeId> {
        let mut fresh = Vec::new();
        for &a in args {
            self.ast.for_each_tree(a, &mut |n| {
                if !self.syms.by_tree.contains_key(&n) {
                    fresh.push(n);
                }
                true
            });
        }
        fresh
    }

    /// Forgets the definitions entered for `trees`, so that typing them again defines them anew.
    pub fn forget_definitions(&mut self, trees: Vec<NodeId>) {
        for n in trees {
            if let Some(s) = self.syms.by_tree.remove(&n) {
                self.syms.def_trees.remove(&s);
                self.syms.param_trees.remove(&s);
                self.syms.completions.remove(&s);
            }
        }
    }
}

/// Tells whether argument `a` is a literal, a path or an instance creation without a body, an
/// application of one to such, a conditional of such, or, defining no member, a function of
/// declared parameter types or an ascription.
pub fn is_plain_arg(ast: &Ast, a: NodeId) -> bool {
    match *ast.tree(a) {
        Tree::Literal { .. } | Tree::Number { .. } | Tree::Ident { .. } => true,
        Tree::Select { qualifier, .. } | Tree::Parens { t: qualifier } => is_plain_arg(ast, qualifier),
        Tree::Block { stats, expr: Some(expr) } if ast.items(stats).is_empty() => is_plain_arg(ast, expr),
        Tree::If { cond, thenp, elsep: Some(elsep), .. } => {
            [cond, thenp, elsep].iter().all(|&t| is_plain_arg(ast, t))
        }
        Tree::Function { args, body, mods: None, .. } => {
            defines_no_member(ast, body)
                && ast.items(args).iter().all(|&p| {
                    matches!(*ast.tree(p), Tree::ValDef { tpt, .. } if !matches!(ast.tree(tpt), Tree::TypeTree))
                })
        }
        Tree::Typed { expr, .. } => defines_no_member(ast, expr),
        Tree::New { tpt } => !matches!(ast.tree(tpt), Tree::Template { .. }),
        Tree::TypeApply { fun, .. } => is_plain_arg(ast, fun),
        Tree::Apply { fun, args } => {
            is_plain_arg(ast, fun) && ast.items(args).iter().all(|&a| is_plain_arg(ast, a))
        }
        _ => false,
    }
}

/// Tells whether `n` arguments are passed to the only one of `syms` as a tuple of their arity.
fn auto_tupled(t: &mut Typer<'_>, (prefix, syms): (TypeId, &[SymbolId]), n: usize, ctx: Ctx) -> bool {
    let &[s] = syms else { return false };
    if n < 2 || !t.is_unary(s) || t.feature_enabled(Features::NO_AUTO_TUPLING, nme::NO_AUTO_TUPLING, ctx) {
        return false;
    }
    let Some(class) = t.resolve_full_name(&format!("scala.Tuple{n}"), true) else { return true };
    let tuple = crate::defn::applied(t.u, class, vec![tasty::NOTHING; n]);
    let (fits, _, _) = t.speculatively(|t| {
        t.param_types(s, Some(prefix), true).is_none_or(|(params, _)| t.conforms(tuple, params[0]))
    });
    fits
}

/// Tells whether argument `a` may be typed without an expected type for a view on the qualifier
/// of its call that kept no typed arguments: a plain argument, or one defining no member, as
/// `{ val x = 5; W(x) }` (dotty's `FunProto.typedArgs` of an argument not cached).
pub fn is_retypable_arg(ast: &Ast, a: NodeId) -> bool {
    is_plain_arg(ast, a) || defines_no_member(ast, a)
}

/// Tells whether `t` defines no class, object, type or method.
fn defines_no_member(ast: &Ast, t: NodeId) -> bool {
    !ast.exists_subtree(t, &|ast, n| {
        matches!(
            ast.tree(n),
            Tree::Template { .. } | Tree::TypeDef { .. } | Tree::ModuleDef { .. } | Tree::DefDef { .. }
        )
    })
}
