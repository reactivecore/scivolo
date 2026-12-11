//! Checks of the trees macros return: `this` only of the classes enclosing it, each symbol
//! defined once, an existing one only in place of the definition it replaces, arguments of their
//! parameters' types.

use super::macro_definitions::is_definition;
use super::{Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// The error of a macro whose closure refers to a named method under `-Xcheck-macros`.
const NAMED_CLOSURE: &str = "Exception occurred while executing macro expansion.\njava.lang.AssertionError: Closures must refer to anonymous functions";

impl Inlining<'_> {
    /// Reports at the outermost inline call that macro result `t` has a closure of a named method
    /// (`has_named_closure`) if the call's file is compiled with `-Xcheck-macros`; whether it did.
    pub fn reports_named_closure(&mut self, t: TNodeId) -> bool {
        let reports = self.host.check_macros(self.outermost_span) && self.has_named_closure(t);
        if reports {
            self.error(self.outermost_span, NAMED_CLOSURE.to_owned());
        }
        reports
    }

    /// Refuses tree `t`, owned by `owner`, if it defines a symbol twice, defines a value or method
    /// that is neither local, nor a member of a class `t` defines, nor one of `members_of`, or
    /// refers to the `this` of a class other than a static object that does not enclose the
    /// reference.
    pub fn check_macro_tree(
        &self,
        t: TNodeId,
        owner: SymbolId,
        members_of: Option<SymbolId>,
    ) -> Result<(), Unsupported> {
        let (mut todo, mut defined) = (vec![(t, owner)], FxHashSet::default());
        while let Some((n, owner)) = todo.pop() {
            if let (T::ValDef { .. } | T::DefDef { .. }, Some(s)) = (self.tpd.tree(n), self.tpd.sym(n))
                && let Some(o) = self.u.symbol(s).owner
                && !self.u.symbol(o).kind.is_term()
                && !defined.contains(&o)
                && members_of != Some(o)
            {
                return Err((
                    self.tpd.span(n),
                    "a macro tree defining a member of a class it does not define",
                )
                    .into());
            }
            let tree = self.tpd.tree(n);
            if let (T::This { .. }, Some(c)) = (tree, self.tpd.sym(n))
                && !(self.u.is_module_class(c) && self.u.is_static_symbol(c))
                && !std::iter::successors(Some(owner), |&o| self.u.symbol(o).owner).any(|o| o == c)
            {
                return Err((self.tpd.span(n), "a macro's this of a class not enclosing it").into());
            }
            if (is_definition(tree) || matches!(tree, T::Bind { .. }))
                && let Some(s) = self.tpd.sym(n)
                && !defined.insert(s)
            {
                return Err((self.tpd.span(n), "a macro tree defining a symbol twice").into());
            }
            let defines = is_definition(tree) || matches!(tree, T::Template { .. });
            let inner = self.tpd.sym(n).filter(|_| defines).unwrap_or(owner);
            let call = if let T::Inlined { call, .. } = *tree { call } else { None };
            todo.extend(self.tpd.children(n).into_iter().filter(|&c| Some(c) != call).map(|c| (c, inner)));
        }
        Ok(())
    }

    /// Reports E007 for each argument of application `t` in a macro's result whose type does not
    /// conform to its parameter's, as `Apply(Select.unique(a, "foo"), List(stringTerm))` for
    /// `def foo(x: Int)` (dotty's retyping of an expansion in `Inliner`); applies a polymorphic
    /// argument to inferred type arguments and converts a constant one as dotty's adaptation
    /// does, `Literal(IntConstant(1))` for `def foo(x: Long)`. Parameters whose types depend on
    /// others, repeated and by-name ones are not checked, nor arguments that conform with opaque
    /// types seen as their right-hand sides. Refused where a polymorphic argument stays a method.
    pub fn check_macro_args(&mut self, t: TNodeId) -> Result<(), Unsupported> {
        let T::Apply { fun, args } = *self.tpd.tree(t) else { return Ok(()) };
        let info = self.u.widen(self.tpd.tpe(fun));
        let Some(method) = self.u.method(info) else { return Ok(()) };
        let params: Vec<TypeId> = method.params.iter().map(|&(_, p)| p).collect();
        if params.len() != self.tpd.items(args).len() {
            return Ok(());
        }

        let at = self.tpd.span(t);
        let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
        self.host.with_poly_args(lent, t, &params).map_err(|r| Unsupported::from((at, r)))?;
        let T::Apply { args, .. } = *self.tpd.tree(t) else { return Ok(()) };
        let mut args = self.tpd.items(args).to_vec();

        let mut converted = false;
        for (arg, param) in args.iter_mut().zip(params) {
            if self.u.by_name(param).is_some()
                || self.u.repeated_elem(param).is_some()
                || self.is_dependent(param)
                || self.conforms_transparently(self.tpd.tpe(*arg), param)
            {
                continue;
            }
            let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
            match self.host.conformed_arg(lent, *arg, param) {
                Some(c) => (*arg, converted) = (c, true),
                None => self.count_speculative_error(),
            }
        }

        if converted {
            let args = self.tpd.list(&args);
            self.tpd.get_mut(t).tree = T::Apply { fun, args };
        }
        Ok(())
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

    /// Whether a closure in tree `t` refers to a method other than an anonymous function, as
    /// `Closure(Ident(namedMethod), None)` makes it (the assertion of dotty's `Closure.apply`
    /// under `-Xcheck-macros`).
    pub fn has_named_closure(&self, t: TNodeId) -> bool {
        let mut todo = vec![t];
        while let Some(n) = todo.pop() {
            if let T::Closure { meth, .. } = *self.tpd.tree(n)
                && let Some(m) = self.tpd.sym(meth)
                && !self.u.symbol(m).name.starts_with(names::nme::ANON_FUN)
            {
                return true;
            }
            todo.extend(self.tpd.children(n));
        }
        false
    }

    /// Whether type `t` refers to a parameter of a method or type lambda.
    fn is_dependent(&mut self, t: TypeId) -> bool {
        self.u.any_part(t, &mut |u, x| matches!(u.ty(x), Type::Param(..)))
    }

    /// Refuses definitions `made` that a macro annotation on `def` with companion `companion`
    /// returned if they add one beside a top-level class, define a symbol twice, or define one
    /// neither of the definitions they replace nor made from `fresh` on (dotty's `checkMacroDef`).
    pub fn check_made(
        &self,
        made: &[TNodeId],
        (def, companion): (TNodeId, Option<TNodeId>),
        fresh: SymbolId,
        span: Span,
    ) -> Result<(), Unsupported> {
        let is_type = |d: TNodeId| matches!(*self.tpd.tree(d), T::TypeDef { rhs, .. } if !matches!(self.tpd.tree(rhs), T::Template { .. }));
        if made.iter().any(|&d| is_type(d)) {
            return Err((span, "a macro annotation returning a type").into());
        }
        let (sym, companion_sym) = (self.tpd.sym(def), companion.and_then(|c| self.tpd.sym(c)));
        let owner = sym.and_then(|s| self.u.symbol(s).owner);
        let top_level = sym.is_some_and(|s| self.u.is_class(s))
            && owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Package);
        if top_level && made.iter().any(|&d| self.tpd.sym(d) != sym && self.tpd.sym(d) != companion_sym) {
            return Err((span, "a macro annotation adding a top-level definition").into());
        }
        let returned = companion.filter(|_| made.iter().any(|&d| self.tpd.sym(d) == companion_sym));
        let replaced = std::iter::once(def).chain(returned);
        let known: FxHashSet<SymbolId> = replaced.flat_map(|d| self.definition_symbols(d)).collect();
        let mut seen = FxHashSet::default();
        for s in made.iter().flat_map(|&d| self.definition_symbols(d)) {
            if !known.contains(&s) && s.0 < fresh.0 {
                return Err((span, "a macro annotation defining a symbol defined elsewhere").into());
            }
            if !seen.insert(s) {
                return Err((span, "a macro annotation defining a symbol twice").into());
            }
        }
        Ok(())
    }
}

/// Replaces the opaque types in `t`, at any depth, by their right-hand sides.
fn without_opaques(u: &mut Universe, t: TypeId) -> TypeId {
    u.map_type(t, &mut |u, x| {
        let expanded = u.dealias_opaque(x);
        (expanded != x).then(|| without_opaques(u, expanded))
    })
}
