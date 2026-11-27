// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Errors inside a function literal whose parameters take an error type, as dotty's
//! `hasInnerErrors` finds them after `WrongNumberOfParameters`.

use super::super::super::Typer;
use super::super::super::overloads::unknown_param_function;
use names::nme;
use syntax::ast::{List, NodeId, TName, Tree};

/// Checks whether function literal `f` without parameter types has an error inside its body when
/// its parameters take an error type, as typed against a function of another arity, so that
/// dotty's `tryWithImplicitOnQualifier` retries no view (`hasErrorArg`, `hasInnerErrors`).
///
/// A parameter `x`, a selection or call on it (`x.name`, `x.f(1)`, `x + 1`) and a block, branch
/// or function result of one have the error type; they are an error at the top, and
/// `x => x.name` is retried. Inside are: a `val`, `var` or `def` without a type that holds one
/// (`x => { val y = x.name; 1 }`, `val (a, b) = (x, 1)`), a match on one with a case that takes
/// the scrutinee's type (`x => x match { case (a, b, c) => a }`, `case y =>`, `case _ =>`,
/// unlike `case y: T =>` or a literal), a `for` over one, and a function argument that errs
/// (`call_errs`). `x => { println(x); 1 }` and `x => (x, 1) match { case (a, b) => 1 }` are
/// retried.
pub fn errs_inside(t: &Typer, f: NodeId) -> bool {
    let Tree::Function { args, body, .. } = *t.ast.tree(f) else { return false };
    let erroneous = Erroneous { t, params: param_names(t, args).collect() };
    t.ast.exists_subtree(body, &|_, n| erroneous.inner_error(n))
}

/// Finds the names of function parameters `params`.
fn param_names<'a>(t: &'a Typer, params: List) -> impl Iterator<Item = TName> + 'a {
    t.ast.items(params).iter().filter_map(|&p| match *t.ast.tree(p) {
        Tree::ValDef { name, .. } => Some(name),
        _ => None,
    })
}

/// Finds the elements of tuple expression `n`, `(a, b)`.
fn tuple_elems(t: &Typer, n: NodeId) -> Option<List> {
    match *t.ast.tree(n) {
        Tree::Tuple { trees } => Some(trees),
        Tree::Apply { fun, args }
            if matches!(*t.ast.tree(fun), Tree::TypedSplice { sym }
            if !sym.is_type && t.text(sym.name).starts_with("scala.Tuple")) =>
        {
            Some(args)
        }
        Tree::Parens { t: e } => tuple_elems(t, e),
        _ => None,
    }
}

/// The parameters of a function literal, taking an error type.
struct Erroneous<'a, 't> {
    t: &'a Typer<'t>,
    params: Vec<TName>,
}

impl Erroneous<'_, '_> {
    /// Checks whether `n` is a tree that types to the error inside an enclosing tree of another
    /// type.
    fn inner_error(&self, n: NodeId) -> bool {
        let t = self.t;
        match *t.ast.tree(n) {
            Tree::ValDef { tpt, rhs: Some(rhs), .. } | Tree::DefDef { tpt, rhs: Some(rhs), .. } => {
                t.is_inferred_tpt(tpt) && self.has_error(rhs)
            }
            Tree::PatDef { tpt, rhs: Some(rhs), .. } => {
                let elems = tuple_elems(t, rhs).map_or(&[][..], |l| t.ast.items(l));
                t.is_inferred_tpt(tpt) && (self.has_error(rhs) || elems.iter().any(|&e| self.has_error(e)))
            }
            Tree::Match { selector: Some(s), cases, .. } => {
                self.has_error(s) && t.ast.items(cases).iter().any(|&c| self.case_takes_scrutinee(c))
            }
            Tree::GenFrom { expr, .. } | Tree::GenAlias { expr, .. } => self.has_error(expr),
            Tree::Apply { fun, args } => self.call_errs(fun, t.ast.items(args)),
            Tree::InfixOp { left, right, .. } => self.call_errs(left, &[right]),
            _ => false,
        }
    }

    /// Checks whether call `fun(args)` has a function argument without parameter types that
    /// errs: any one where `fun` has the error type, as `x.map(y => 1)`, else, where `fun` or
    /// another argument refers to a parameter, one whose parameters, taken as erroneous too, give
    /// an error, as `Some(x).map(y => y.name)` (not `Some(x).map(y => 1)` or a case lambda).
    fn call_errs(&self, fun: NodeId, args: &[NodeId]) -> bool {
        let t = self.t;
        let functions: Vec<NodeId> = args.iter().filter_map(|&a| unknown_param_function(t, a)).collect();
        if functions.is_empty() {
            return false;
        }
        if self.has_error(fun) {
            return true;
        }
        let refers = |n| {
            t.ast.exists_subtree(
                n,
                &|ast, m| matches!(*ast.tree(m), Tree::Ident { name } if self.params.contains(&name)),
            )
        };
        if !refers(fun) && !args.iter().any(|&a| unknown_param_function(t, a).is_none() && refers(a)) {
            return false;
        }
        functions.iter().any(|&f| {
            let Tree::Function { args, body, .. } = *t.ast.tree(f) else { return false };
            let mut params = self.params.clone();
            params.extend(param_names(t, args));
            let nested = Erroneous { t, params };
            nested.has_error(body) || t.ast.exists_subtree(body, &|_, n| nested.inner_error(n))
        })
    }

    /// Checks whether expression `n` types to the error of the parameters.
    fn has_error(&self, n: NodeId) -> bool {
        let ast = &*self.t.ast;
        match *ast.tree(n) {
            Tree::Ident { name } => self.params.contains(&name),
            Tree::Select { qualifier: e, .. }
            | Tree::TypeApply { fun: e, .. }
            | Tree::InfixOp { left: e, .. }
            | Tree::PostfixOp { od: e, .. }
            | Tree::PrefixOp { od: e, .. }
            | Tree::Parens { t: e }
            | Tree::Annotated { arg: e, .. }
            | Tree::Function { body: e, .. }
            | Tree::Block { expr: Some(e), .. } => self.has_error(e),
            Tree::Apply { fun, .. } => self.has_error(fun),
            Tree::If { thenp, elsep, .. } => {
                self.has_error(thenp) || elsep.is_some_and(|e| self.has_error(e))
            }
            Tree::Match { cases, .. } => (ast.items(cases).iter())
                .any(|&c| matches!(*ast.tree(c), Tree::CaseDef { body, .. } if self.has_error(body))),
            _ => false,
        }
    }

    /// Checks whether the pattern of case `c` takes the type of the scrutinee: a variable, `_`,
    /// a binder of one or an extractor, not a typed pattern or a literal.
    fn case_takes_scrutinee(&self, c: NodeId) -> bool {
        let Tree::CaseDef { pat, .. } = *self.t.ast.tree(c) else { return false };
        self.takes_scrutinee(pat)
    }

    /// Checks whether pattern `p` takes the type of the scrutinee.
    fn takes_scrutinee(&self, p: NodeId) -> bool {
        let t = self.t;
        match *t.ast.tree(p) {
            Tree::Ident { name } => {
                let text = t.text(name.name);
                text == nme::WILDCARD || text.starts_with(|c: char| c.is_lowercase())
            }
            Tree::Bind { body, .. } => self.takes_scrutinee(body),
            Tree::Alternative { trees } => t.ast.items(trees).iter().any(|&a| self.takes_scrutinee(a)),
            Tree::Apply { .. } | Tree::Tuple { .. } | Tree::Parens { .. } => true,
            _ => false,
        }
    }
}
