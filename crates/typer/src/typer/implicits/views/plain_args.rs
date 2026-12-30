//! Arguments a view search or overload resolution types speculatively before the application
//! types them, whose local definitions are entered anew when typed again.

use super::super::super::{Pt, Typer};
use crate::ctx::Ctx;
use names::nme;
use syntax::ast::{Ast, NodeId, Tree};
use syntax::config::Features;
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Finds the arguments of `proto` that `qualifier_view` checks `syms`, members `name` of
    /// `prefix`, against: `None` if it tries no view for them, as for a constructor, arguments
    /// typed before but not kept by a failed call to them, arguments auto-tupled, a call not tried
    /// again (`is_call_retried`), or arguments
    /// not all literals or paths unless a failed call to `syms` may keep them typed, as the block
    /// in `1 + { val x = 5; x * big }`.
    pub fn viewed_args(
        &mut self,
        (prefix, syms): (TypeId, &[SymbolId]),
        name: &str,
        proto: usize,
        ctx: Ctx,
    ) -> Option<Vec<NodeId>> {
        if !self.is_call_retried((prefix, syms), proto) {
            return None;
        }
        let args = self.untupled_args(proto, syms).unwrap_or_else(|| self.protos[proto].args.clone());
        let p = &self.protos[proto];
        let kept = p.typed.is_some() && self.late_views.kept_args(proto);
        let keepable = args == p.args && (kept || p.typed.is_none() && self.args_keepable(proto));
        if name == nme::CONSTRUCTOR
            || (p.typed.is_some() && !kept)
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

    /// Types the arguments of `proto` speculatively without expected types, as dotty's
    /// `FunProto.typedArgs` in `isMatchedBy` does to decide between conversions or alternatives:
    /// their types, or `None` if one defines a class, is a sequence argument or a method, or
    /// typing them reports or refuses something. Their definitions and fresh names are given
    /// back, so that typing them again gives the same ones.
    pub fn explored_arg_types(&mut self, proto: usize) -> Option<Vec<TypeId>> {
        let (args, arg_ctx) = (self.protos[proto].args.clone(), self.protos[proto].ctx);
        if self.protos[proto].typed.is_some()
            || !args.iter().all(|&a| is_explorable_arg(self.ast, a) && !self.is_sequence_arg(a))
        {
            return None;
        }

        let names = self.fresh.counters();
        let tried = self.forgetting_definitions(&args, |t| {
            t.explored(|t| {
                let mut types = Vec::new();
                for &a in &args {
                    let value = match *t.ast.tree(a) {
                        Tree::NamedArg { arg, .. } => arg,
                        _ => a,
                    };
                    let typed = t.typed(value, Pt::Any, arg_ctx);
                    let tpe = t.zonk(t.tpd.tpe(typed));
                    let info = t.method_info(tpe).unwrap_or(tpe);
                    if matches!(t.u.ty(info), Type::Method { .. } | Type::Poly { .. }) {
                        return None;
                    }
                    types.push(tpe);
                }
                Some(types)
            })
        });
        self.fresh.reset_counters(names);
        tried.result.filter(|_| tried.diags.is_empty() && tried.clean)
    }

    /// Forgets the definitions entered for `trees`, so that typing them again defines them anew.
    pub fn forget_definitions(&mut self, trees: Vec<NodeId>) {
        for n in trees {
            if let Some(s) = self.syms.by_tree.remove(&n) {
                self.syms.def_trees.remove(&s);
                let file = self.file_of(self.ast.span(n));
                if let Some(classes) = self.syms.class_trees.get_mut(&file).filter(|_| self.u.is_class(s)) {
                    classes.retain(|&(c, _)| c != s);
                }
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
    let (fits, _) = t.speculatively(|t| {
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

/// Tells whether argument `a` may be typed speculatively without an expected type: one that
/// defines no class, object or type, as
/// `{ def f(s: String) = s; f("a") }` (dotty's `FunProto.typedArgs` in `isMatchedBy`).
fn is_explorable_arg(ast: &Ast, a: NodeId) -> bool {
    !ast.exists_subtree(a, &|ast, n| {
        matches!(ast.tree(n), Tree::Template { .. } | Tree::TypeDef { .. } | Tree::ModuleDef { .. })
    })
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
