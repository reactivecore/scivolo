//! Whether dotty types a tree with the expected type the typer adapts it to and reports a mismatch
//! with no retry: the trees from the unit's or `typeChecks` code's root down to it are definitions,
//! right-hand sides, blocks, branches, closure bodies, assignments to a variable by its name, or
//! arguments of a call `certain_arg` accepts.

use super::Typer;
use super::mismatch_args::Arg;
use crate::ctx::Ctx;
use names::nme;
use syntax::ast::{Ast, List, NodeId, Span, Tree};
use tasty::tags::MUTABLE;
use tasty::{Kind, SymbolId, Type};

impl Typer<'_> {
    /// Whether the tree at `span`, typed in `ctx`, is where dotty types it with the same expected
    /// type and reports a mismatch; the trees at `span` lie on one path.
    pub fn certain_context(&mut self, span: Span, ctx: Ctx) -> bool {
        self.certain_mismatch_context(span, ctx, Arg::Mismatch(None))
    }

    /// Whether `certain_context` holds for the tree at `span`, or dotty reports there too, for
    /// `Arg::Mismatch` of its type `found`, a mismatch where it types the tree with an expected
    /// type that differs from the typer's only in type arguments, or, for `Arg::Search`, that an
    /// implicit of a fully defined type is missing (`certain_arg`).
    pub fn certain_mismatch_context(&mut self, span: Span, ctx: Ctx, arg: Arg) -> bool {
        let Some((root, path)) = self.mismatch_path(span) else { return false };
        self.u.symbol(ctx.owner).name != nme::CONSTRUCTOR
            && path.iter().filter(|&&n| has_span(self.ast, n, span)).count()
                == count_spans(self.ast, root, span)
            && path.windows(2).all(|w| self.certain_edge(w[0], w[1], ctx, arg))
    }

    /// Whether dotty types child `child` of `parent` with the expected type the typer does.
    fn certain_edge(&mut self, parent: NodeId, child: NodeId, ctx: Ctx, arg: Arg) -> bool {
        let in_list = |t: &Self, l: List| t.ast.items(l).contains(&child);
        match self.ast.tree(parent).clone() {
            Tree::PackageDef { stats, .. } | Tree::Block { stats, expr: None } => in_list(self, stats),
            Tree::Template { body, .. } => in_list(self, body),
            Tree::ModuleDef { imp, .. } => imp == child,
            Tree::TypeDef { rhs, .. } => rhs == child && matches!(self.ast.tree(rhs), Tree::Template { .. }),
            Tree::ValDef { rhs, .. } | Tree::DefDef { rhs, .. } => rhs == Some(child),
            Tree::Block { .. } | Tree::Thicket { .. } | Tree::Parens { .. } | Tree::Return { .. } => true,
            Tree::If { .. } => true,
            Tree::Match { cases, .. } => in_list(self, cases),
            Tree::CaseDef { body, .. } => body == child,
            Tree::Try { expr, cases, .. } => expr == child || in_list(self, cases),
            Tree::ParsedTry { expr, handler, .. } => {
                expr == child
                    || handler == Some(child)
                        && matches!(self.ast.tree(child), Tree::Match { selector: None, .. })
            }
            Tree::Function { body, .. } => body == child,
            Tree::Import { expr, .. } => expr == child,
            Tree::Typed { expr, tpt } => {
                let plain = match *self.ast.tree(tpt) {
                    Tree::Ident { name } => self.text(name.name) != nme::WILDCARD_STAR,
                    Tree::Annotated { .. } => false,
                    _ => true,
                };
                expr == child && plain
            }
            Tree::Assign { lhs, rhs } => rhs == child && self.is_var(lhs, ctx),
            Tree::Apply { fun, args } => in_list(self, args) && self.certain_arg(fun, args, child, arg, ctx),
            _ => false,
        }
    }

    /// Whether `lhs` names a variable, local or the only member of its name.
    fn is_var(&mut self, lhs: NodeId, ctx: Ctx) -> bool {
        let Tree::Ident { name } = *self.ast.tree(lhs) else { return false };
        let text = self.text(name.name).to_owned();
        let Some(s) = self.only_ref(&text, false, ctx) else { return false };
        let sym = self.u.symbol(s);
        sym.kind == Kind::Val && sym.flags.has(MUTABLE) && self.type_is_settled(s)
    }

    /// Whether `fun` applied to the argument lists `lists` calls a method that `accepts` and dotty
    /// finds as the only alternative and, if dotty retries a failed call with a view on the
    /// qualifier (`retried`), no view may replace: a method, an object's method or `apply`, a
    /// method of a value's class (of the unit if `retried`), or, applied to one list, a class's
    /// constructor.
    pub fn plain_callee(
        &mut self,
        fun: NodeId,
        lists: &[List],
        retried: bool,
        ctx: Ctx,
        accepts: &mut dyn FnMut(&mut Self, SymbolId) -> bool,
    ) -> bool {
        let (owner, name) = match *self.ast.tree(fun) {
            Tree::Ident { name } => {
                let text = self.text(name.name).to_owned();
                if self.defined_in(lists, &text) {
                    return false;
                }
                let Some(s) = self.only_ref(&text, false, ctx) else { return false };
                if self.u.symbol(s).kind == Kind::Def {
                    return accepts(self, s);
                }
                (s, nme::APPLY.to_owned())
            }
            Tree::Select { qualifier, name } => {
                let text = self.text(name.name).to_owned();
                match *self.ast.tree(qualifier) {
                    Tree::Ident { name: q } => {
                        let q = self.text(q.name).to_owned();
                        if self.defined_in(lists, &q) {
                            return false;
                        }
                        let Some(s) = self.only_ref(&q, false, ctx) else { return false };
                        (s, text)
                    }
                    Tree::New { tpt } if text == nme::CONSTRUCTOR => {
                        let &[args] = lists else { return false };
                        return self.plain_constructor(tpt, self.ast.items(args).len(), ctx);
                    }
                    _ => return false,
                }
            }
            _ => return false,
        };
        let Some((class, site)) = self.callee_site(owner, retried) else { return false };
        match self.class_members(class, &name)[..] {
            [m] if !accepts(self, m) => false,
            [_] if !retried => true,
            [_] if self.in_checked_code(fun) => !self.may_extend_or_view((class, site), &name, ctx),
            [_] => !self.may_supply((class, site), &name, ctx),
            _ => false,
        }
    }

    /// Whether `new C(..)` with `arity` arguments calls the only constructor of a class without
    /// type parameters.
    fn plain_constructor(&mut self, tpt: NodeId, arity: usize, ctx: Ctx) -> bool {
        let Tree::Ident { name } = *self.ast.tree(tpt) else { return false };
        let text = self.text(name.name).to_owned();
        let Some(c) = self.only_ref(&text, true, ctx) else { return false };
        let class = self.u.symbol(c).kind == Kind::Class;
        if !class || !self.u.type_params(c).is_empty() || !self.is_concrete_class(c) {
            return false;
        }
        matches!(self.class_members(c, nme::CONSTRUCTOR)[..], [init] if self.is_monomorphic(init, arity))
    }

    /// The only symbol `name` refers to in `ctx`, a term the class it is found in has no other
    /// member of that name.
    fn only_ref(&mut self, name: &str, is_type: bool, ctx: Ctx) -> Option<SymbolId> {
        let Ok(Some(found)) = self.find_ref(name, is_type, ctx) else { return None };
        let [s] = found.syms[..] else { return None };
        let owner = self.u.symbol(s).owner?;
        let kind = self.u.symbol(owner).kind;
        if is_type || kind == Kind::Package || kind.is_term() {
            return Some(s);
        }
        let class = match found.prefix {
            Some(p) if !matches!(self.u.ty(p), Type::Package(_)) => {
                let widened = self.u.widen(p);
                let top_level =
                    self.u.symbol(owner).owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Package);
                self.u.class_symbol(widened).or(top_level.then_some(owner))?
            }
            _ => Some(owner).filter(|&o| self.u.symbol(o).kind == Kind::Class)?,
        };
        (self.class_members(class, name).len() == 1).then_some(s)
    }

    /// Whether a definition or parameter under the trees of `lists` is named `name`.
    fn defined_in(&self, lists: &[List], name: &str) -> bool {
        let defines = |ast: &Ast, n: NodeId| match *ast.tree(n) {
            Tree::ValDef { name: d, .. }
            | Tree::DefDef { name: d, .. }
            | Tree::Bind { name: d, .. }
            | Tree::ModuleDef { name: d, .. } => self.text(d.name) == name,
            _ => false,
        };
        lists.iter().flat_map(|&l| self.ast.items(l)).any(|&a| self.ast.exists_subtree(a, &defines))
    }
}

/// Whether a tree from the start to the end of `span` is `from` or under it; the trees from `from`
/// to the innermost such tree pushed onto `path` if so.
pub fn node_path(ast: &Ast, from: NodeId, span: Span, path: &mut Vec<NodeId>) -> bool {
    path.push(from);
    let here = has_span(ast, from, span);
    let found = ast.child_nodes(from).into_iter().any(|n| node_path(ast, n, span, path));
    if !found && !here {
        path.pop();
    }
    found || here
}

/// The number of trees at or under `from` from the start to the end of `span`.
fn count_spans(ast: &Ast, from: NodeId, span: Span) -> usize {
    let below: usize = ast.child_nodes(from).into_iter().map(|n| count_spans(ast, n, span)).sum();
    below + usize::from(has_span(ast, from, span))
}

fn has_span(ast: &Ast, n: NodeId, span: Span) -> bool {
    ast.span(n).start() == span.start() && ast.span(n).end() == span.end()
}
