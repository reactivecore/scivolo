//! Trees dotty types the same whatever the expected type, and references whose types do not rest
//! on what the typer infers.

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::Tree;
use tasty::tags::{ABSTRACT, INLINE, MACRO, OBJECT, TRAIT, TRANSPARENT};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Whether dotty types `tree` the same whatever the expected type: a literal, `this`, an
    /// ascription `e: T` but `e: _*` and `e: @a`, a reference to a member that is not overloaded,
    /// or an application of such a method that takes neither type parameters nor implicits.
    pub fn is_plain_tree(&mut self, tree: TNodeId) -> bool {
        match *self.tpd.tree(tree) {
            T::Literal { .. } | T::This { .. } => true,
            T::Typed { tpt, .. } => {
                let tpe = self.tpd.tpe(tree);
                !matches!(self.tpd.tree(tpt), T::Annotated { .. }) && self.repeated_elem(tpe).is_none()
            }
            T::Ident { .. } | T::Select { .. } => {
                self.tpd.sym(tree).is_some_and(|s| self.is_single_member(tree, s))
            }
            T::Apply { fun, .. } => {
                let fun_tpe = self.tpd.tpe(fun);
                let info = self.method_info(fun_tpe).unwrap_or(fun_tpe);
                let explicit = self.u.method(info).is_some_and(|m| !m.implicit);
                let new = match *self.tpd.tree(fun) {
                    T::Select { qualifier, .. } if matches!(self.tpd.tree(qualifier), T::New { .. }) => {
                        let class = self.tpd.tpe(qualifier);
                        Some(self.u.class_symbol(class).is_some_and(|c| self.is_concrete_class(c)))
                    }
                    _ => None,
                };
                let written = new.is_some() || !self.tpd.span(fun).is_synthetic();
                let plain_fun =
                    matches!(self.tpd.tree(fun), T::Ident { .. } | T::Select { .. } | T::Apply { .. });
                new != Some(false) && explicit && plain_fun && written && self.is_plain_tree(fun)
            }
            _ => false,
        }
    }

    /// Whether `tree` is the expansion of a call of a transparent inline method, or a call of an
    /// inline or a generic method that is not transparent, not a macro and without implicit
    /// clauses, whose result type as the call instantiates it is fully defined and does not conform
    /// to `pt`: as `fail1.ok()` of `ok[E, A](t: Either[E, A])(): A` with
    /// `fail1: Either[Int, String]` and `pt` `Int`. dotty's constraint of the result by `pt` fails
    /// then, so it types the call without `pt` and adapts it, or its expansion if transparent, to
    /// `pt`; its typer expands only transparent calls (`Inlines.needsInlining`). A method that is
    /// not inline needs `is_fixed_before_last_clause`.
    pub fn is_unconstrained_expansion(&mut self, tree: TNodeId, pt: TypeId) -> bool {
        let (call, transparent) = match *self.tpd.tree(tree) {
            T::Inlined { call: Some(call), .. } => (call, true),
            T::Apply { .. } => (tree, false),
            _ => return false,
        };
        let Some(m) = self.tpd.sym(self.tpd.meth_part(call)) else { return false };
        let flags = self.u.symbol(m).flags;
        let info = self.u.info(m);
        let generic = matches!(self.u.ty(info), Type::Poly { .. });
        if flags.has(TRANSPARENT) != transparent || !flags.has(INLINE) && !generic || flags.has(MACRO) {
            return false;
        }
        if !flags.has(INLINE) && !self.is_fixed_before_last_clause(call, m, info) {
            return false;
        }
        let mut info = self.u.strip_poly(info);
        while let Some(clause) = self.u.method(info) {
            if clause.implicit {
                return false;
            }
            info = clause.result;
        }
        let tpe = self.tpd.tpe(call);
        self.types().is_fully_defined(tpe) && !self.types().frozen_conforms(tpe, pt)
    }

    /// Whether `call` applies every parameter clause of generic method `m` of type `info`, more
    /// than one, and its type parameters occur in no parameter of the last clause and in its
    /// result type only as all of it, as `A` in `ok[E, A](t: Either[E, A])(): A`: dotty types the
    /// earlier clauses without the expected type (`IgnoredProto`).
    fn is_fixed_before_last_clause(&mut self, call: TNodeId, m: SymbolId, info: TypeId) -> bool {
        let Type::Poly { binder, .. } = *self.u.ty(info) else { return false };
        let is_param = |u: &tasty::Universe, p: TypeId| {
            u.param_ref(p).is_some_and(|(b, _)| b == binder)
                || matches!(*u.ty(p), Type::Sym(None, s)
                    if u.symbol(s).kind == Kind::TypeParam && u.symbol(s).owner == Some(m))
        };
        let mentions = |u: &tasty::Universe, t: TypeId| u.any_part(t, &mut |u, p| is_param(u, p));
        let (mut applied, mut fun) = (0, call);
        while let T::Apply { fun: f, .. } = *self.tpd.tree(fun) {
            (applied, fun) = (applied + 1, f);
        }
        let (mut clauses, mut last_free, mut result) = (0, true, self.u.strip_poly(info));
        while let Some(clause) = self.u.method(result) {
            last_free = clause.params.iter().all(|&(_, p)| !mentions(self.u, p));
            (clauses, result) = (clauses + 1, clause.result);
        }
        let shape = !matches!(self.u.ty(result), Type::Poly { .. }) && applied == clauses;
        let bare = is_param(self.u, result) || !mentions(self.u, result);
        clauses > 1 && shape && last_free && bare
    }

    /// Whether `tree` is a closure `(x: T) => e` of a `FunctionN` type whose parameter types are
    /// all written, which dotty types as the same function when its expected type is no function
    /// or a single abstract method type the closure's method does not conform to.
    pub fn is_written_closure(&mut self, tree: TNodeId) -> bool {
        let T::Block { stats, expr } = *self.tpd.tree(tree) else { return false };
        let (T::Closure { tpt: None, .. }, &[def]) = (self.tpd.tree(expr), self.tpd.items(stats)) else {
            return false;
        };
        let T::DefDef { paramss, .. } = *self.tpd.tree(def) else { return false };
        let params: Vec<TNodeId> =
            self.tpd.clause_items(paramss).iter().flat_map(|&l| self.tpd.items(l)).copied().collect();
        let written = params.iter().all(|&p| {
            let T::ValDef { tpt, .. } = *self.tpd.tree(p) else { return false };
            let span = self.tpd.span(tpt);
            !span.is_synthetic() && span.start() < span.end()
        });
        let tpe = self.tpd.tpe(tree);
        written && self.types().is_function_type(tpe)
    }

    /// Whether reference `tree` to `s`, not an inline value or parameter, a transparent inline method
    /// or a macro and of a settled type, finds no other term or type member, as `s` is, of that name
    /// in its prefix's class or else its owner, or `s` is local or top-level. dotty's typer expands
    /// only transparent calls (`Inlines.needsInlining`).
    fn is_single_member(&mut self, tree: TNodeId, s: SymbolId) -> bool {
        let (flags, kind) = (self.u.symbol(s).flags, self.u.symbol(s).kind);
        let expanded = kind != Kind::Def || flags.has(TRANSPARENT) || flags.has(MACRO);
        if flags.has(INLINE) && expanded || !self.type_is_settled(s) {
            return false;
        }
        let Some(owner) = self.u.symbol(s).owner else { return false };
        if self.u.symbol(owner).kind.is_term() || self.u.symbol(owner).kind == Kind::Package {
            return true;
        }
        let prefix = match self.u.sym_ref(self.tpd.tpe(tree)) {
            Some((Some(p), _)) if self.u.package_of(p).is_none() => Some(p),
            _ => None,
        };
        let class = match prefix {
            Some(p) => {
                let widened = self.u.widen(p);
                self.u.class_symbol(widened)
            }
            None => Some(owner).filter(|&o| self.u.symbol(o).kind == Kind::Class),
        };
        let Some(class) = class else { return false };
        let (name, is_type) = (self.u.symbol(s).name.clone(), self.u.is_type_symbol(s));
        let members = self.class_members(class, &name);
        members.into_iter().filter(|&m| self.u.is_type_symbol(m) == is_type).count() == 1
    }

    /// Whether the type of `s` does not rest on what the typer infers for its definition in this
    /// unit: a constructor's, written, or that of a literal right-hand side; a closure's
    /// parameter's only if `closure_param_settled`.
    pub fn type_is_settled(&mut self, s: SymbolId) -> bool {
        if self.u.symbol(s).name == nme::CONSTRUCTOR {
            return true;
        }
        if self.syms.closure_syms.contains(&s) {
            return self.closure_param_settled(s);
        }
        let Some((&id, _)) = self.syms.by_tree.iter().find(|&(_, &v)| v == s) else { return true };
        let (Tree::ValDef { tpt, rhs, .. } | Tree::DefDef { tpt, rhs, .. }) = *self.ast.tree(id) else {
            return true;
        };
        let literal =
            rhs.is_some_and(|r| matches!(self.ast.tree(r), Tree::Literal { .. } | Tree::Number { .. }));
        literal || !self.is_inferred_tpt(tpt)
    }

    /// Determines the class whose members a selection from term `s` finds, with its type: an
    /// object's class, or the class without type parameters, of the unit if `unit_only`, of a
    /// value or parameter whose type is settled.
    pub fn callee_site(&mut self, s: SymbolId, unit_only: bool) -> Option<(SymbolId, TypeId)> {
        if self.u.symbol(s).flags.has(OBJECT) {
            let class = self.u.module_class(s)?;
            return Some((class, crate::defn::type_ref(self.u, s)));
        }
        if !matches!(self.u.symbol(s).kind, Kind::Val | Kind::Param) || !self.type_is_settled(s) {
            return None;
        }
        self.complete(s);
        let site = self.u.info(s);
        let site = self.u.widen(site);
        let class = self.types().direct_class(site)?;
        let unit_class = self.syms.flags.contains_key(&class) && !self.u.is_module_class(class);
        ((unit_class || !unit_only) && self.u.type_params(class).is_empty()).then_some((class, site))
    }

    /// Whether `new` may instantiate class `c`: neither abstract nor a trait.
    pub fn is_concrete_class(&self, c: SymbolId) -> bool {
        let flags = self.u.symbol(c).flags;
        !flags.has(ABSTRACT) && !flags.has(TRAIT)
    }
}
