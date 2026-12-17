//! The kinds of type parameters that type arguments are checked against.

use super::Typer;
use crate::symbols::Completion;
use syntax::ast::{NodeId, Tree};
use tasty::{Kind, TypeId};

/// The deepest nesting of type parameters whose kinds `same_param_kinds` compares.
const MAX_KIND_DEPTH: u32 = 8;

/// The kind of a type parameter as `type_args_problem` checks an argument against it.
pub enum ParamKind {
    /// Takes that many type parameters.
    Arity(usize),
    /// Bounded by `AnyKind`.
    AnyKind,
    /// Not known: its tree is completing without a type lambda, or the constructor is no class
    /// or named type.
    Unknown,
}

impl Typer<'_> {
    /// Determines the kind of the `i`th type parameter of `tycon`; while a class's parameter is
    /// not completed, that of its tree in the primary constructor if it takes parameters.
    pub fn param_kind(&mut self, tycon: TypeId, i: usize) -> ParamKind {
        self.known_param_kind(tycon, i).unwrap_or(ParamKind::Unknown)
    }

    fn known_param_kind(&mut self, tycon: TypeId, i: usize) -> Option<ParamKind> {
        let c = self.u.sym_of(tycon)?;
        if matches!(self.u.symbol(c).kind, Kind::Type | Kind::TypeParam) {
            if let Some(&Completion::Completing(tree)) = self.syms.completions.get(&c) {
                let Tree::TypeDef { rhs, .. } = *self.ast.tree(tree) else { return None };
                let Tree::LambdaTypeTree { tparams, .. } = *self.ast.tree(rhs) else { return None };
                return lambda_tree_arity(self, *self.ast.items(tparams).get(i)?).map(ParamKind::Arity);
            }
            self.complete(c);
            let info = self.u.info(c);
            let lambda = self.u.bounds(info).map_or(info, |(_, hi)| hi);
            let bounds = self.u.lambda(lambda)?.params.get(i)?.1;
            return Some(self.bounds_kind(bounds));
        }
        if self.u.symbol(c).kind != Kind::Class {
            return None;
        }
        let p = *self.u.type_params(c).get(i)?;
        if self.syms.completions.get(&p).is_some_and(|c| !matches!(c, Completion::Done)) {
            return lambda_tree_arity(self, self.class_param_tree(c, i)?).map(ParamKind::Arity);
        }
        let info = self.u.info(p);
        Some(self.bounds_kind(info))
    }

    /// Determines the bounds of the `i`th type parameter of `tycon`, a completed class or named
    /// type lambda.
    pub fn declared_param_bounds(&mut self, tycon: TypeId, i: usize) -> Option<TypeId> {
        let c = self.u.sym_of(tycon)?;
        let p = match self.u.symbol(c).kind {
            Kind::Class => *self.u.type_params(c).get(i)?,
            Kind::Type | Kind::TypeParam => c,
            _ => return None,
        };
        if !matches!(self.syms.completions.get(&p), None | Some(Completion::Done)) {
            return None;
        }
        let info = self.u.info(p);
        if p != c {
            return Some(info);
        }
        let lambda = self.u.bounds(info).map_or(info, |(_, hi)| hi);
        Some(self.u.lambda(lambda)?.params.get(i)?.1)
    }

    /// Whether type constructor `arg` takes parameters of the kinds of those of the type
    /// parameter of bounds `bounds`, nested ones included, as `[X] =>> List` does not for
    /// `F[G[_]]` (dotty's `hasSameKindAs` on their parameters); `true` for `AnyKind` and where
    /// either takes no parameters.
    pub fn same_param_kinds(&mut self, arg: TypeId, bounds: TypeId) -> bool {
        let hi = self.bounds_of(bounds).1;
        self.same_param_kinds_within(arg, hi, MAX_KIND_DEPTH)
    }

    fn same_param_kinds_within(&mut self, a: TypeId, b: TypeId, depth: u32) -> bool {
        let Some(depth) = depth.checked_sub(1) else { return true };
        let params = |t: &mut Self, x| {
            let x = t.u.dealias(x);
            t.u.lambda(x).map(|l| l.param_types())
        };
        let (Some(pa), Some(pb)) = (params(self, a), params(self, b)) else { return true };
        let any_kind = |t: &mut Self, hi| t.u.class_symbol(hi) == Some(t.u.defn().any_kind);
        pa.len() == pb.len()
            && pa.into_iter().zip(pb).all(|(x, y)| {
                let ((_, x, n), (_, y, m)) = (self.bounds_of(x), self.bounds_of(y));
                any_kind(self, x) || any_kind(self, y) || n == m && self.same_param_kinds_within(x, y, depth)
            })
    }

    /// The kind of a type parameter with bounds `bounds`.
    fn bounds_kind(&mut self, bounds: TypeId) -> ParamKind {
        let (_, hi, arity) = self.bounds_of(bounds);
        match self.u.class_symbol(hi) == Some(self.u.defn().any_kind) {
            true => ParamKind::AnyKind,
            false => ParamKind::Arity(arity),
        }
    }
}

/// The number of type parameters of type parameter tree `p`; `None` if it has none.
fn lambda_tree_arity(t: &Typer, p: NodeId) -> Option<usize> {
    let Tree::TypeDef { rhs, .. } = *t.ast.tree(p) else { return None };
    let Tree::LambdaTypeTree { tparams, .. } = *t.ast.tree(rhs) else { return None };
    Some(t.ast.items(tparams).len())
}
