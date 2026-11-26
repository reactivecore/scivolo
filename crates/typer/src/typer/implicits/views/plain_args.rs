//! Arguments a view search types speculatively before the application types them: literals,
//! paths and the like, whose local definitions are entered anew when typed again.

use super::super::super::Typer;
use syntax::ast::{Ast, NodeId, Tree};

impl Typer<'_> {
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

/// Tells whether `t` defines no class, object, type or method.
fn defines_no_member(ast: &Ast, t: NodeId) -> bool {
    !ast.exists_subtree(t, &|ast, n| {
        matches!(
            ast.tree(n),
            Tree::Template { .. } | Tree::TypeDef { .. } | Tree::ModuleDef { .. } | Tree::DefDef { .. }
        )
    })
}
