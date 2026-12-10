//! Whether dotty reports a mismatch of a call's argument: one of a method of one parameter list,
//! or one passed explicitly to an implicit clause, as `w` in `f(1)(w)` for
//! `def f[T](t: T)(implicit w: OW[T])`.

use super::Typer;
use crate::ctx::Ctx;
use syntax::ast::{List, NodeId, Tree};
use tasty::{Binding, SymbolId, Type, TypeId};

/// The error an argument's context is checked for.
#[derive(Clone, Copy)]
pub enum Arg {
    /// A type mismatch of the argument, of the given type if known.
    Mismatch(Option<TypeId>),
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
    /// ascription, and `fun` is a `plain_callee` of one parameter list (for `Arg::Search` and a
    /// mismatch of a known type also a polymorphic one, or one with one implicit clause after it;
    /// applied to explicit type arguments, one per type parameter, both) or a
    /// `certain_implicit_arg` call. Only if `at`, `child` itself is the mismatching tree, does
    /// the mismatch tell what the views `plain_callee` rules out take.
    pub fn certain_arg(
        &mut self,
        fun: NodeId,
        args: List,
        child: NodeId,
        at: bool,
        arg: Arg,
        ctx: Ctx,
    ) -> bool {
        let found = match arg {
            Arg::Mismatch(found) => found,
            Arg::Search => None,
        };
        let plain = |t: &Self, l: List| {
            let items = t.ast.items(l);
            items.iter().all(|&a| !matches!(t.ast.tree(a), Tree::NamedArg { .. } | Tree::Typed { .. }))
        };
        if !plain(self, args) {
            return false;
        }

        if let Tree::Apply { fun: callee, args: first } = *self.ast.tree(fun) {
            return plain(self, first) && self.certain_implicit_arg(callee, [first, args], child, found, ctx);
        }
        let arity = self.ast.items(args).len();
        let index = self.ast.items(args).iter().position(|&a| a == child).filter(|_| at);
        let call_arg = found.zip(index).map(|(found, index)| CallArg { index, found });
        if let Tree::TypeApply { fun: callee, args: targs } = *self.ast.tree(fun) {
            let given = self.ast.items(targs).len();
            let accepts =
                &mut |t: &mut Self, m| t.type_param_count(m) == given && t.one_clause(m, arity, true);
            return self.plain_callee(callee, &[args], true, call_arg, ctx, accepts);
        }
        let poly = matches!(arg, Arg::Search | Arg::Mismatch(Some(_)));
        self.plain_callee(fun, &[args], true, call_arg, ctx, &mut |t, m| t.one_clause(m, arity, poly))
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
    /// `lists`, with the expected type the typer does, or one with other type arguments that the
    /// type `found` of `child` conforms to neither: `callee` is a method `plain_callee` finds
    /// with a first explicit clause, then an `implicit` clause and no more; a polymorphic one
    /// only if `found`'s classes do not derive from the class of the parameter `child` is passed
    /// to. dotty retries no view on the qualifier where such an argument fails (`typedApply`).
    fn certain_implicit_arg(
        &mut self,
        callee: NodeId,
        lists: [List; 2],
        child: NodeId,
        found: Option<TypeId>,
        ctx: Ctx,
    ) -> bool {
        let [first, args] = lists;
        let (first_arity, arity) = (self.ast.items(first).len(), self.ast.items(args).len());
        let Some(index) = self.ast.items(args).iter().position(|&a| a == child) else { return false };
        self.plain_callee(callee, &lists, false, None, ctx, &mut |t, m| {
            t.implicit_clause_param(m, first_arity, arity, index)
                .is_some_and(|(param, poly)| !poly || found.is_some_and(|f| t.excludes(param, f)))
        })
    }

    /// The type of parameter `index` of the implicit clause of method `m`, which takes
    /// `first_arity` parameters in its first clause and `arity` in that `implicit` one, none
    /// repeated and no clause after them, and whether `m` has type parameters.
    fn implicit_clause_param(
        &mut self,
        m: SymbolId,
        first_arity: usize,
        arity: usize,
        index: usize,
    ) -> Option<(TypeId, bool)> {
        self.complete(m);
        let info = self.u.info(m);
        let poly = matches!(self.u.ty(info), Type::Poly { .. });
        let info = self.u.strip_poly(info);
        let Binding { params, result, implicit: false, .. } = self.u.method(info)? else { return None };
        let first: Vec<TypeId> = params.iter().map(|&(_, p)| p).collect();
        let Binding { params, result, implicit: true, contextual: false, .. } = self.u.method(result)? else {
            return None;
        };
        let implicits: Vec<TypeId> = params.iter().map(|&(_, p)| p).collect();
        let curried = matches!(self.u.ty(result), Type::Method { .. } | Type::Poly { .. });
        let repeated = first.iter().chain(&implicits).any(|&p| self.repeated_elem(p).is_some());
        let fits = first.len() == first_arity && implicits.len() == arity && !curried && !repeated;
        fits.then(|| (implicits[index], poly))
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
