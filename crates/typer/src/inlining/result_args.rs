//! Checks and adaptations of the arguments, right-hand sides and conditions in a macro's result.

use super::{Inlining, Unsupported};
use crate::protected_access::is_jdk;
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::dependent_params::applied_result;
use tasty::{Binder, Kind, NameId, SymbolId, Type, TypeId, Universe};

impl Inlining<'_> {
    /// Retypes the arguments of application `t`, the right-hand side of definition or assignment `t`
    /// or the condition of `if` or case `t`, a node of a macro's result.
    pub fn check_macro_node(&mut self, t: TNodeId) -> Result<(), Unsupported> {
        self.check_macro_rhs(t);
        self.check_macro_args(t)
    }

    /// Retypes the arguments of application `t` in a macro's result as dotty's retyping of an
    /// expansion in `Inliner` does:
    /// - a polymorphic argument is applied to inferred type arguments, `Lib.take(Lib.pick)` to
    ///   `Lib.take(Lib.pick[String])`;
    /// - a constant converts, `Literal(IntConstant(1))` for `def foo(x: Long)`;
    /// - one argument of a repeated parameter becomes its one element, `Lib.f(a)` for
    ///   `def f(xs: Int*)` the call `Lib.f([a : Int]*)`;
    /// - an argument whose type does not conform to its parameter's (or element type) is dotty's
    ///   E007, as `Apply(Select.unique(a, "foo"), List(stringTerm))` for `def foo(x: Int)`.
    ///
    /// By-name parameters, ones whose types depend on other clauses, `Object` ones of JDK methods and
    /// arguments that conform with opaque types seen as their right-hand sides are not checked.
    /// Refused where a polymorphic argument stays a method.
    fn check_macro_args(&mut self, t: TNodeId) -> Result<(), Unsupported> {
        let T::Apply { fun, args } = *self.tpd.tree(t) else { return Ok(()) };
        let info = self.u.widen(self.tpd.tpe(fun));
        let Some(method) = self.u.method(info) else { return Ok(()) };
        let (binder, params) = (method.binder, method.params.to_vec());
        let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
        let clause = (binder, names.as_slice());
        let items = self.tpd.items(args).to_vec();
        if params.len() != items.len() {
            return Ok(());
        }
        let params = self.applied_formals(&params, clause, self.method_of(fun), &items);

        let last = items.last().copied();
        let repeated = params.last().and_then(|&p| self.repeated_param_elem(p));
        let elem_arg = repeated.is_some() && last.is_some_and(|a| !self.is_sequence_arg(a));
        let mut formals = params.clone();
        if let (true, Some(elem), Some(f)) = (elem_arg, repeated, formals.last_mut()) {
            *f = elem;
        }

        let at = self.tpd.span(t);
        let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
        self.host.with_poly_args(lent, t, &formals).map_err(|r| Unsupported::from((at, r)))?;
        let T::Apply { args, .. } = *self.tpd.tree(t) else { return Ok(()) };
        let mut args = self.tpd.items(args).to_vec();

        let mut converted = false;
        for (arg, &formal) in args.iter_mut().zip(&formals) {
            if self.u.by_name(formal).is_some()
                || self.u.repeated_elem(formal).is_some()
                || self.is_dependent(formal)
                || self.takes_any_java_value(self.tpd.sym(fun), formal)
                || self.conforms_transparently(self.tpd.tpe(*arg), formal)
            {
                continue;
            }
            let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
            match self.host.conformed_arg(lent, *arg, formal) {
                Some(c) => (*arg, converted) = (c, true),
                None => self.count_speculative_error(),
            }
        }

        if let (true, Some(last), Some(&param)) = (elem_arg, args.last_mut(), params.last()) {
            let meth = self.tpd.sym(fun);
            let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
            (*last, converted) = (self.host.macro_vararg(lent, *last, param, meth), true);
        }
        if converted {
            let args = self.tpd.list(&args);
            self.tpd.get_mut(t).tree = T::Apply { fun, args };
        }
        Ok(())
    }

    /// Retypes the right-hand side of definition or assignment `t`, or the condition of `if` or
    /// guarded case `t`, in a macro's result as dotty's `InlineTyper` does: a constant converts,
    /// `val x: Long = 1`, a value for `Unit` is discarded; another type than the declared one is
    /// dotty's E007, as `ValDef(x, Some('{ 1 }.asTerm))` for `x: String` or `If('{ 1 }.asTerm, a, b)`.
    /// Types that name a type member of a local class or a parameter of a method type are not checked.
    fn check_macro_rhs(&mut self, t: TNodeId) {
        let (required, rhs) = match *self.tpd.tree(t) {
            T::ValDef { tpt, rhs: Some(rhs), .. } | T::DefDef { tpt, rhs: Some(rhs), .. } => {
                (self.tpd.get(tpt).tpe, rhs)
            }
            T::Assign { lhs, rhs } => (self.tpd.get(lhs).tpe.map(|l| self.u.widen(l)), rhs),
            T::If { cond, .. } | T::WhileDo { cond, .. } | T::CaseDef { guard: Some(cond), .. } => {
                (Some(self.u.class_ref(crate::defn::BOOLEAN)), cond)
            }
            _ => return,
        };
        let (Some(required), Some(found)) = (required, self.tpd.get(rhs).tpe) else { return };
        let widened = self.u.widen(found);
        if self.conforms_transparently(found, required)
            || self.is_dependent(widened)
            || self.is_dependent(required)
            || names_local_class_member(self.u, widened)
            || names_local_class_member(self.u, required)
        {
            return;
        }

        let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
        let Some(converted) = self.host.conformed_arg(lent, rhs, required) else {
            self.tpd.get_mut(rhs).tpe = Some(self.u.intern_type(Type::Error));
            return self.count_speculative_error();
        };
        match &mut self.tpd.get_mut(t).tree {
            T::ValDef { rhs, .. } | T::DefDef { rhs, .. } => *rhs = Some(converted),
            T::Assign { rhs, .. } => *rhs = converted,
            _ => {}
        }
    }

    /// Determines the types of parameters `params` of clause `clause` of method `method` for
    /// arguments `args`: a reference to a parameter, as in `(o: Dep, x: o.T)`, becomes the
    /// argument's type.
    fn applied_formals(
        &mut self,
        params: &[(NameId, TypeId)],
        clause: (Binder, &[NameId]),
        method: Option<SymbolId>,
        args: &[TNodeId],
    ) -> Vec<TypeId> {
        let types: Vec<TypeId> = args.iter().map(|&a| self.tpd.tpe(a)).collect();
        params.iter().map(|&(_, p)| applied_result(self.u, p, clause, method, &types)).collect()
    }

    /// Finds the method that `fun` refers to, also applied to type arguments, as `Ov.gen[Int]`, or to
    /// earlier clauses.
    fn method_of(&self, mut fun: TNodeId) -> Option<SymbolId> {
        while let T::TypeApply { fun: inner, .. } | T::Apply { fun: inner, .. } = *self.tpd.tree(fun) {
            fun = inner;
        }
        self.tpd.sym(fun)
    }

    /// Gives the element type of repeated parameter type `p`, by-name or not.
    fn repeated_param_elem(&mut self, p: TypeId) -> Option<TypeId> {
        let value = self.u.by_name(p).unwrap_or(p);
        self.u.repeated_elem(value)
    }

    /// Whether argument `a` is a sequence passed to a repeated parameter, as `Typed(xs, <repeated>)`
    /// or `Repeated(elems, tpt)`.
    fn is_sequence_arg(&mut self, a: TNodeId) -> bool {
        let tpe = self.u.widen(self.tpd.tpe(a));
        matches!(self.tpd.tree(a), T::SeqLiteral { .. }) || self.u.repeated_elem(tpe).is_some()
    }

    /// Whether `found` conforms to `required`, also with opaque types seen as their right-hand
    /// sides, as dotty's opaque proxies of inlined code make them.
    fn conforms_transparently(&mut self, found: TypeId, required: TypeId) -> bool {
        if self.u.is_subtype(found, required) {
            return true;
        }
        let found = self.u.widen(found);
        let (found, required) = (without_opaques(self.u, found), without_opaques(self.u, required));
        self.u.is_subtype(found, required)
    }

    /// Whether parameter type `formal` of `method` is the `Object` of a JDK class, which takes any
    /// value (dotty's `FromJavaObject`), as that of `String.valueOf`.
    fn takes_any_java_value(&mut self, method: Option<SymbolId>, formal: TypeId) -> bool {
        let owner = method.and_then(|m| self.u.symbol(m).owner);
        owner.is_some_and(|o| is_jdk(self.u, o)) && self.u.class_symbol(formal) == Some(self.u.defn().object)
    }

    /// Whether type `t` refers to a parameter of a method or type lambda.
    fn is_dependent(&mut self, t: TypeId) -> bool {
        self.u.any_part(t, &mut |u, x| matches!(u.ty(x), Type::Param(..)))
    }
}

/// Replaces the opaque types in `t`, at any depth, by their right-hand sides.
fn without_opaques(u: &mut Universe, t: TypeId) -> TypeId {
    u.map_type(t, &mut |u, x| {
        let expanded = u.dealias_opaque(x);
        (expanded != x).then(|| without_opaques(u, expanded))
    })
}

/// Whether `t` names a class or type that is a member of a class in a term, as `O.A` for a local
/// `object O { class A }`, whose copies do not always have equal prefixes.
fn names_local_class_member(u: &Universe, t: TypeId) -> bool {
    u.any_part(t, &mut |u, part| {
        let member = u.sym_of(part).filter(|&s| matches!(u.symbol(s).kind, Kind::Class | Kind::Type));
        let class = member.and_then(|s| u.symbol(s).owner).filter(|&o| u.is_class(o));
        std::iter::successors(class, |&o| u.symbol(o).owner).any(|o| u.symbol(o).kind.is_term())
    })
}
