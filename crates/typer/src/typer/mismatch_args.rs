//! Whether dotty reports an error of a call's argument where the typer does: one of a method of
//! one parameter list, or one passed explicitly to an implicit clause, as `w` in `f(1)(w)` for
//! `def f(t: Int)(implicit w: OW[Int])`.

use super::Typer;
use crate::ctx::Ctx;
use syntax::ast::{List, NodeId, Tree};
use tasty::{Binding, SymbolId, Type, TypeId};

/// The error an argument's context is checked for.
#[derive(Clone, Copy, PartialEq)]
pub enum Arg {
    /// An error of the argument other than `Search`.
    Mismatch,
    /// A missing implicit of a fully defined type in the argument.
    Search,
}

/// The argument of a call whose mismatch is reported: its position and its type.
#[derive(Clone, Copy)]
pub struct CallArg {
    pub index: usize,
    pub found: TypeId,
}

impl Typer<'_> {
    /// Tells whether dotty types argument `child` in `args` of `fun(args)` with the expected
    /// type the typer does and reports the error `arg` names: no argument is named or an
    /// ascription, and `fun` is a `plain_callee` of one parameter list (for `Arg::Search` also a
    /// polymorphic one, or one with one implicit clause after it; applied to explicit type
    /// arguments, one per type parameter, both) or a `certain_implicit_arg` call.
    pub fn certain_arg(&mut self, fun: NodeId, args: List, child: NodeId, arg: Arg, ctx: Ctx) -> bool {
        let plain = |t: &Self, l: List| {
            let items = t.ast.items(l);
            items.iter().all(|&a| !matches!(t.ast.tree(a), Tree::NamedArg { .. } | Tree::Typed { .. }))
        };
        if !plain(self, args) {
            return false;
        }

        if let Tree::Apply { fun: callee, args: first } = *self.ast.tree(fun) {
            return plain(self, first) && self.certain_implicit_arg(callee, [first, args], child, ctx);
        }
        let arity = self.ast.items(args).len();
        if let Tree::TypeApply { fun: callee, args: targs } = *self.ast.tree(fun) {
            let given = self.ast.items(targs).len();
            let accepts =
                &mut |t: &mut Self, m| t.type_param_count(m) == given && t.one_clause(m, arity, true);
            return self.plain_callee(callee, &[args], true, ctx, accepts);
        }
        let poly = arg == Arg::Search;
        self.plain_callee(fun, &[args], true, ctx, &mut |t, m| t.one_clause(m, arity, poly))
    }

    /// The number of type parameters of method `m`.
    fn type_param_count(&mut self, m: SymbolId) -> usize {
        self.complete(m);
        let info = self.u.info(m);
        self.u.poly(info).map_or(0, |p| p.params.len())
    }

    /// Whether method `m` takes `arity` parameters, none repeated, in one explicit parameter list
    /// and no type parameters.
    pub fn is_monomorphic(&mut self, m: SymbolId, arity: usize) -> bool {
        self.one_clause(m, arity, false)
    }

    /// Whether method `m` takes `arity` parameters, none repeated, in one explicit parameter list
    /// and, unless `poly`, no type parameters nor an implicit clause after it.
    fn one_clause(&mut self, m: SymbolId, arity: usize, poly: bool) -> bool {
        self.complete(m);
        let info = self.u.info(m);
        let info = if poly { self.u.strip_poly(info) } else { info };
        let Some(Binding { params, result, implicit: false, .. }) = self.u.method(info) else {
            return false;
        };
        let params: Vec<TypeId> = params.iter().map(|&(_, p)| p).collect();
        let result = match self.u.method(result) {
            Some(Binding { implicit: true, result, .. }) if poly => result,
            _ => result,
        };
        let curried = matches!(self.u.ty(result), Type::Method { .. } | Type::Poly { .. });
        params.len() == arity && !curried && params.into_iter().all(|p| self.repeated_elem(p).is_none())
    }

    /// Tells whether dotty types argument `child` of `callee(a..)(w..)`, whose argument lists are
    /// `lists`, with the expected type the typer does: `callee` is a monomorphic method
    /// `plain_callee` finds with a first explicit clause, then an `implicit` clause and no more.
    /// dotty retries no view on the qualifier where such an argument fails (`typedApply`).
    fn certain_implicit_arg(&mut self, callee: NodeId, lists: [List; 2], child: NodeId, ctx: Ctx) -> bool {
        let [first, args] = lists;
        let (first_arity, arity) = (self.ast.items(first).len(), self.ast.items(args).len());
        if !self.ast.items(args).contains(&child) {
            return false;
        }
        self.plain_callee(callee, &lists, false, ctx, &mut |t, m| {
            t.plain_implicit_clause(m, first_arity, arity)
        })
    }

    /// Tells whether method `m`, without type parameters, takes `first_arity` parameters in its
    /// first clause and `arity` in an `implicit` one, none repeated and no clause after them.
    fn plain_implicit_clause(&mut self, m: SymbolId, first_arity: usize, arity: usize) -> bool {
        self.complete(m);
        let info = self.u.info(m);
        if matches!(self.u.ty(info), Type::Poly { .. }) {
            return false;
        }
        let Some(Binding { params, result, implicit: false, .. }) = self.u.method(info) else { return false };
        let first: Vec<TypeId> = params.iter().map(|&(_, p)| p).collect();
        let Some(Binding { params, result, implicit: true, contextual: false, .. }) = self.u.method(result)
        else {
            return false;
        };
        let implicits: Vec<TypeId> = params.iter().map(|&(_, p)| p).collect();
        let curried = matches!(self.u.ty(result), Type::Method { .. } | Type::Poly { .. });
        let repeated = first.iter().chain(&implicits).any(|&p| self.repeated_elem(p).is_some());
        first.len() == first_arity && implicits.len() == arity && !curried && !repeated
    }

    /// Tells whether no class `found` is made of derives from the class of `param`, so that
    /// `found` conforms to `param` for no type arguments.
    pub fn excludes(&mut self, param: TypeId, found: TypeId) -> bool {
        let param = self.u.dealias(param);
        let Some(p) = self.types().direct_class(param) else { return false };
        let Some(classes) = self.found_classes(found) else { return false };
        let b = self.u.defn();
        let (nothing, null) = (b.nothing, b.null);
        classes.into_iter().all(|c| c != nothing && c != null && !self.u.derives_from(c, p))
    }
}
