// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeApplications.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! The arities of type constructors (dotty's `typeParams`, `hkTypeParams`), the bounds of type
//! parameters of any kind, and the checks of type arguments against them.

use super::Typer;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, Tree};
use tasty::{Kind, SymbolId, Type, TypeId, TypeVars};

impl Typer<'_> {
    /// How many type parameters type constructor `t` takes: a class's, a type lambda's, a type
    /// member's as the refinements of its prefix give it.
    pub fn type_arity(&mut self, t: TypeId) -> usize {
        self.type_arity_within(t, 32)
    }

    fn type_arity_within(&mut self, t: TypeId, depth: u32) -> usize {
        let Some(depth) = depth.checked_sub(1) else { return 0 };
        match *self.u.ty(t) {
            Type::Sym(pre, s) => match self.u.symbol(s).kind {
                Kind::Class if self.is_pending_plain_class(s) => 0,
                Kind::Class => {
                    if matches!(
                        self.syms.completions.get(&s),
                        Some(crate::symbols::Completion::Pending { .. })
                    ) {
                        self.complete(s);
                    }
                    self.u.type_params(s).len()
                }
                Kind::Type | Kind::TypeParam => {
                    if let Some(n) = self.arity_while_completing(s) {
                        return n;
                    }
                    self.complete(s);
                    if let Some(n) = self.completing_arity(s) {
                        return n;
                    }
                    let info = self.types().refined_info(pre, s);
                    match self.info_arity(info, depth) {
                        0 => self.seen_info_arity(pre, s, depth),
                        n => n,
                    }
                }
                _ => 0,
            },
            Type::Lambda { params, .. } => self.u.params_of(params).len(),
            Type::TypeRef(pre, name) => match self.u.refinement_named(pre, name) {
                Some(info) => self.info_arity(info, depth),
                None => self.u.resolve_ref(t).map_or(0, |s| {
                    let sym = self.u.intern_type(Type::Sym(Some(pre), s));
                    self.type_arity_within(sym, depth)
                }),
            },
            Type::Applied(tycon, _) => {
                if let Some(s) = self.u.sym_of(tycon) {
                    self.complete(s);
                }
                let reduced = self.u.dealias(t);
                if reduced != t {
                    return self.type_arity_within(reduced, depth);
                }
                self.applied_upper(t).map_or(0, |hi| self.type_arity_within(hi, depth))
            }
            Type::Annotated(parent, _) => self.type_arity_within(parent, depth),
            Type::Var(v) => match self.constraint.instance(v).or_else(|| self.constraint.declared_upper(v)) {
                Some(t) => self.type_arity_within(t, depth),
                None => 0,
            },
            _ => 0,
        }
    }

    /// Determines whether type argument `t` is `Nothing` or an alias of it, which takes the place
    /// of a type parameter of any kind (dotty's `preCheckKind`).
    pub fn is_nothing_arg(&mut self, t: TypeId) -> bool {
        let widened = self.u.widen(t);
        let dealiased = self.u.dealias(widened);
        self.u.is_nothing_ref(dealiased)
    }

    /// Whether `t` refers to a type symbol being completed.
    pub fn is_completing_type(&mut self, t: TypeId) -> bool {
        self.u.sym_of(t).is_some_and(|s| {
            self.u.is_type_symbol(s)
                && matches!(self.syms.completions.get(&s), Some(crate::symbols::Completion::Completing(_)))
        })
    }

    /// Reports the arguments `args` of types `types` of type application `id` of `tycon` that
    /// `check_args_not_cyclic` reports, or else each wildcard if `tycon` is a type definition
    /// other than a class or opaque type that `id` is in: `S[?]` in `type S[X] = Set[S[?]]` (dotty's
    /// `checkNoWildcard` of a `Provisional` type constructor). Returns whether there is one.
    pub fn check_type_args(
        &mut self,
        id: NodeId,
        tycon: TypeId,
        (args, types): (&[TNodeId], &[TypeId]),
    ) -> bool {
        if self.check_args_not_cyclic(id, types) {
            return true;
        }
        let completing = self.u.sym_of(tycon).and_then(|s| match self.syms.completions.get(&s) {
            Some(&crate::symbols::Completion::Completing(tree))
                if !self.u.is_class(s) && !self.u.symbol(s).is_opaque() =>
            {
                Some(tree)
            }
            _ => None,
        });
        if !completing.is_some_and(|tree| self.ast.span(tree).contains(self.ast.span(id))) {
            return false;
        }
        let mut found = false;
        for (&a, &t) in args.iter().zip(types) {
            if self.u.bounds(t).is_some() {
                self.error_at(self.tpd.span(a), "no wildcard type allowed here");
                found = true;
            }
        }
        found
    }

    /// Whether `s` is a class without type parameters not completed yet.
    pub fn is_pending_plain_class(&self, s: SymbolId) -> bool {
        match self.syms.completions.get(&s) {
            Some(&crate::symbols::Completion::Pending { tree, .. }) => self.pending_class_arity(tree) == 0,
            _ => false,
        }
    }

    /// How many type parameters the class that `tree` defines declares (dotty's
    /// `completerTypeParams`).
    fn pending_class_arity(&self, tree: NodeId) -> usize {
        let Tree::TypeDef { rhs, .. } = *self.ast.tree(tree) else { return 0 };
        let Tree::Template { body, .. } = *self.ast.tree(rhs) else { return 0 };
        let is_param = |&&s: &&NodeId| match *self.ast.tree(s) {
            Tree::TypeDef { mods, .. } => self.ast.modifiers(mods).flags.is(syntax::ast::flags::TYPE_PARAM),
            _ => false,
        };
        self.ast.items(body).iter().take_while(is_param).count()
    }

    /// How many type parameters type member `s` declares while its info is completed and is not
    /// provisional (dotty's `completerTypeParams`).
    fn arity_while_completing(&self, s: SymbolId) -> Option<usize> {
        let Some(&crate::symbols::Completion::Completing(tree)) = self.syms.completions.get(&s) else {
            return None;
        };
        let Tree::TypeDef { rhs, .. } = *self.ast.tree(tree) else { return None };
        match *self.ast.tree(rhs) {
            _ if self.is_match_alias(tree) => None,
            Tree::LambdaTypeTree { tparams, .. } => Some(self.ast.items(tparams).len()),
            _ => Some(0),
        }
    }

    /// How many type parameters the definition of `s` being completed, or of type parameter `s`,
    /// declares, `F[X] <: …`.
    fn completing_arity(&self, s: SymbolId) -> Option<usize> {
        let tree = match self.syms.completions.get(&s) {
            Some(&crate::symbols::Completion::Completing(tree)) => tree,
            _ => *self.syms.param_trees.get(&s)?,
        };
        let Tree::TypeDef { rhs, .. } = *self.ast.tree(tree) else { return None };
        let Tree::LambdaTypeTree { tparams, .. } = *self.ast.tree(rhs) else { return None };
        Some(self.ast.items(tparams).len())
    }

    /// How many type parameters type member `s` of a class takes as seen from prefix `pre`, as
    /// `List`'s one of `t.Y` for `t: T[List]` and `trait T[X <: AnyKind] { type Y = X }`.
    fn seen_info_arity(&mut self, pre: Option<TypeId>, s: SymbolId, depth: u32) -> usize {
        let Some(pre) = pre else { return 0 };
        let class_member = self.u.symbol(s).owner.is_some_and(|o| self.u.is_class(o));
        if self.u.symbol(s).kind != Kind::Type || !class_member || matches!(self.u.ty(pre), Type::This(_)) {
            return 0;
        }
        let info = self.u.member_info(pre, s);
        self.info_arity(info, depth)
    }

    /// How many type parameters a type member of info `info` takes.
    fn info_arity(&mut self, info: TypeId, depth: u32) -> usize {
        match *self.u.ty(info) {
            Type::Alias(a) | Type::Bounds(_, a) => self.type_arity_within(a, depth),
            Type::Lambda { params, .. } => self.u.params_of(params).len(),
            _ => 0,
        }
    }

    /// The lower and upper bound of type parameter info `bounds` and the arity of the parameter;
    /// of a higher-kinded one, `[X] =>> >: L <: H`, `[X] =>> L` and `[X] =>> H`, the lower one
    /// `None` for `Nothing`.
    pub fn bounds_of(&mut self, bounds: TypeId) -> (Option<TypeId>, TypeId, usize) {
        match *self.u.ty(bounds) {
            Type::Bounds(lo, hi) => (Some(lo), hi, self.type_arity(hi)),
            Type::Lambda { binder, params, result } => {
                let (lo, hi) = self.u.bounds(result).unwrap_or((result, result));
                let bottom = self.u.is_nothing_bound(lo);
                let arity = self.u.params_of(params).len();
                let mut lambda = |result| self.u.intern_type(Type::Lambda { binder, params, result });
                let lo = lambda(lo);
                ((!bottom).then_some(lo), lambda(hi), arity)
            }
            _ => (Some(bounds), bounds, self.type_arity(bounds)),
        }
    }
}
