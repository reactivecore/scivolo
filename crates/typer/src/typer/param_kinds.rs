//! The kinds of type parameters that type arguments are checked against.

use super::Typer;
use crate::symbols::Completion;
use syntax::ast::{NodeId, Tree};
use tasty::{ANY, Kind, SymbolId, Type, TypeId, TypeVars};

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

/// The kind of a type as `same_param_kinds` compares it.
enum KindShape {
    /// A type that takes no type parameters.
    Proper,
    /// Not known: a definition it depends on is being completed.
    Unknown,
    /// A type constructor taking parameters of these bounds, with that result.
    Constructor(Vec<TypeId>, TypeId),
}

impl Typer<'_> {
    /// Determines the kind of the `i`th type parameter of `tycon` or of what it is an alias of; while a class's parameter is
    /// not completed, that of its tree in the primary constructor if it takes parameters.
    pub fn param_kind(&mut self, tycon: TypeId, i: usize) -> ParamKind {
        let known = self.known_param_kind(tycon, i).or_else(|| {
            let aliased = self.u.dealias(tycon);
            let bounds = self.u.lambda(aliased)?.params.get(i)?.1;
            Some(self.bounds_kind(bounds))
        });
        known.unwrap_or(ParamKind::Unknown)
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

    /// Whether type argument `arg` has the kind of the type parameter of bounds `bounds`, nested
    /// parameters and results of type lambdas included, as `[X] =>> List`, `class Foo[A]` or a
    /// type parameter `A[_]` does not for `F[G[_]]` (dotty's `hasSameKindAs`); `true` for
    /// `AnyKind` and where a kind is not known yet.
    pub fn same_param_kinds(&mut self, arg: TypeId, bounds: TypeId) -> bool {
        let hi = self.bounds_of(bounds).1;
        self.same_kind_within(arg, hi, MAX_KIND_DEPTH)
    }

    fn same_kind_within(&mut self, a: TypeId, b: TypeId, depth: u32) -> bool {
        let Some(depth) = depth.checked_sub(1) else { return true };
        let any_kind = |t: &mut Self, x| t.u.class_symbol(x) == Some(t.u.defn().any_kind);
        if any_kind(self, a) || any_kind(self, b) {
            return true;
        }
        match (self.kind_shape(a, depth), self.kind_shape(b, depth)) {
            (KindShape::Unknown, _) | (_, KindShape::Unknown) | (KindShape::Proper, KindShape::Proper) => {
                true
            }
            (KindShape::Constructor(pa, ra), KindShape::Constructor(pb, rb)) => {
                pa.len() == pb.len()
                    && self.same_kind_within(ra, rb, depth)
                    && pa.into_iter().zip(pb).all(|(x, y)| {
                        let (x, y) = (self.bounds_of(x).1, self.bounds_of(y).1);
                        self.same_kind_within(x, y, depth)
                    })
            }
            _ => false,
        }
    }

    /// Determines the kind of type `t`: a type lambda's, a class's with type parameters, or that
    /// of the upper bound of an abstract type or type parameter (dotty's `typeParams` and
    /// `hkResult`).
    fn kind_shape(&mut self, t: TypeId, depth: u32) -> KindShape {
        let t = self.u.dealias(t);
        if let Some(l) = self.u.lambda(t) {
            return KindShape::Constructor(l.param_types(), l.result);
        }
        let (pre, s) = match *self.u.ty(t) {
            Type::Var(v) => {
                let bound = self.constraint.instance(v).or_else(|| self.constraint.declared_upper(v));
                return match (bound, depth.checked_sub(1)) {
                    (Some(b), Some(depth)) => self.kind_shape(b, depth),
                    _ => KindShape::Unknown,
                };
            }
            Type::Applied(tycon, _) if self.u.sym_of(tycon).is_some_and(|c| self.u.is_class(c)) => {
                return KindShape::Proper;
            }
            Type::Sym(pre, s) => (pre, s),
            Type::TypeRef(pre, _) => match self.u.resolve_ref(t) {
                Some(s) => (Some(pre), s),
                None => return KindShape::Unknown,
            },
            _ => return KindShape::Unknown,
        };
        match self.u.symbol(s).kind {
            Kind::Class => self.class_kind(s),
            Kind::Type | Kind::TypeParam if self.is_done(s) => {
                let info = self.types().refined_info(pre, s);
                let hi = self.bounds_of(info).1;
                match self.u.lambda(hi) {
                    Some(l) => KindShape::Constructor(l.param_types(), l.result),
                    None => KindShape::Unknown,
                }
            }
            _ => KindShape::Unknown,
        }
    }

    /// Determines the kind of class `c`, of its type parameters.
    fn class_kind(&mut self, c: SymbolId) -> KindShape {
        if self.is_pending_plain_class(c) {
            return KindShape::Proper;
        }
        self.complete(c);
        let params = self.u.type_params(c).to_vec();
        if params.iter().any(|&p| !self.is_done(p)) {
            return KindShape::Unknown;
        }
        match params.is_empty() {
            true => KindShape::Proper,
            false => KindShape::Constructor(params.iter().map(|&p| self.u.info(p)).collect(), ANY),
        }
    }

    /// Whether the info of symbol `s` is complete.
    fn is_done(&self, s: SymbolId) -> bool {
        matches!(self.syms.completions.get(&s), None | Some(Completion::Done))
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
