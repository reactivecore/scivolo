//! Whether the match types and compile-time operations of type trees reduce, or stay unreduced
//! as dotty keeps them.

use super::Typer;
use crate::ctx::{Ctx, Mode};
use crate::defn::COMPILETIME_OPS;
use crate::tpd::TNodeId;
use syntax::ast::NodeId;
use tasty::tags::{CASE, FINAL, OBJECT};
use tasty::{Kind, Type, TypeId, Universe};

/// The type `NamedTuple.From`.
const NAMED_TUPLE_FROM: &str = "scala.NamedTuple$.From";
/// The operations of `scala.compiletime.ops` the typer never evaluates.
const UNEVALUATED_OPS: [&str; 3] = [
    "scala.compiletime.ops.any$.ToString",
    "scala.compiletime.ops.any$.IsConst",
    "scala.compiletime.ops.int$.ToString",
];

impl Typer<'_> {
    /// Whether compile-time operation `tycon[args]` normalizes or, referring to an abstract type,
    /// a value's singleton type or a wildcard, stays as dotty keeps it.
    pub fn folds(&mut self, tycon: TypeId, args: &[TypeId]) -> bool {
        let op = self.u.intern_applied(tycon, args);
        self.u.try_normalize(op).is_some()
            || self.refers_to_abstract(op, true)
            || args.iter().any(|&a| self.u.bounds(a).is_some())
    }

    /// Checks applied type tree `id` of type constructor tree `tpt` and argument types `args`:
    /// reports dotty's error of an operation whose fold fails, as `/ by zero` for `1 / 0` or
    /// `F[2]` with `type F[N] = N / 0` (dotty's `TypeError` of `runConstantOp`), and refuses a
    /// `scala.compiletime.ops` operation that neither folds nor stays as dotty keeps it, outside
    /// a `constValue` argument; gives the error tree or the refusal.
    pub fn check_compiletime_op(
        &mut self,
        id: NodeId,
        tpt: TNodeId,
        args: &[TypeId],
        ctx: Ctx,
    ) -> Option<TNodeId> {
        let tycon = self.tpd.tpe(tpt);
        let op = self.u.intern_applied(tycon, args);
        if let Some(message) = self.u.fold_failure(op) {
            return Some(self.error(id, message.to_owned()));
        }
        let is_op = self.tpd.sym(tpt).is_some_and(|s| self.u.full_name(s).starts_with(COMPILETIME_OPS));
        if ctx.mode.is(Mode::CONST_VALUE_ARG) || !is_op || self.folds(tycon, args) {
            return None;
        }
        Some(self.unsupported(id, "compile-time operation type"))
    }

    /// Tells whether a part of `t` is an operation dotty evaluates and the typer does not:
    /// `ops.any.ToString[A]`, `ops.any.IsConst[A]` or `ops.int.ToString[A]` with `A` no type
    /// parameter or abstract type, an operation of an unknown value, as `x.type * y.type` of
    /// `mult(mult(1, 1), 1)`, or `NamedTuple.From[a.type]` of a value of a case class.
    pub fn has_unevaluated_op(&mut self, t: TypeId) -> bool {
        let t = self.zonk(t);
        self.type_parts(t).into_iter().any(|p| self.is_unevaluated_op(p))
    }

    fn is_unevaluated_op(&mut self, t: TypeId) -> bool {
        let Some((tycon, args)) = self.u.applied(t).map(|(f, a)| (f, a.to_vec())) else { return false };
        let Some(op) = self.u.sym_of(tycon) else { return false };
        let name = self.u.full_name(op);
        if name == NAMED_TUPLE_FROM {
            let case = |u: &mut Universe, a| u.class_symbol(a).is_some_and(|c| u.symbol(c).flags.has(CASE));
            return self.u.try_normalize(t).is_none() && args.into_iter().any(|a| case(self.u, a));
        }
        if !name.starts_with(COMPILETIME_OPS) || self.u.try_normalize(t).is_some() {
            return false;
        }
        match UNEVALUATED_OPS.contains(&name.as_str()) {
            true => !args.into_iter().any(|a| self.refers_to_abstract(a, false)),
            false => args.into_iter().any(|a| {
                let skolem = |u: &mut Universe, p| matches!(u.ty(p), Type::Skolem(..));
                self.u.any_part_mut(a, &mut |u, p| skolem(u, p))
            }),
        }
    }

    /// Whether `t` is a match type that refers to no type parameter, parameter or abstract type,
    /// takes no `this` of a class that may be extended, and does not reduce, though not for
    /// certain as dotty keeps it.
    pub fn is_ground_match(&mut self, t: TypeId) -> bool {
        let dealiased = self.u.dealias(t);
        if !matches!(self.u.ty(dealiased), Type::Match { .. }) || self.u.try_normalize(t).is_some() {
            return false;
        }
        let args = self.u.applied(t).map(|(_, args)| args.to_vec()).unwrap_or_default();
        let open_this = args.into_iter().any(|a| match self.u.this_of(a) {
            Some(c) => self.u.class_symbol(c).is_some_and(|c| {
                let flags = self.u.symbol(c).flags;
                !flags.has(OBJECT) && !flags.has(FINAL)
            }),
            None => false,
        });
        !open_this && !self.refers_to_abstract(t, false) && !self.u.certainly_stuck(t)
    }

    /// Whether `t` is a match type that refers to no type parameter, parameter or type with
    /// distinct bounds, and whose selector matches none of its cases (dotty's `NoMatches`), as
    /// `M[Boolean]` with only `case Int` or `Tuple.Head[EmptyTuple]`.
    pub fn matches_no_case(&mut self, t: TypeId) -> bool {
        let dealiased = self.u.dealias(t);
        let open = self.u.any_part_mut(t, &mut |u, part| {
            let Some(s) = u.sym_of(part) else { return false };
            match u.symbol(s).kind {
                Kind::TypeParam | Kind::Param => true,
                Kind::Type => {
                    let info = u.info(s);
                    u.bounds(info).is_some_and(|(lo, hi)| lo != hi)
                }
                _ => false,
            }
        });
        matches!(self.u.ty(dealiased), Type::Match { .. }) && !open && self.u.matches_no_case(t)
    }

    /// Whether `t` refers to a type parameter, a parameter or an abstract type, also one only a
    /// refinement of its prefix declares, or a value if `values`.
    fn refers_to_abstract(&mut self, t: TypeId, values: bool) -> bool {
        self.u.any_part_mut(t, &mut |u, part| {
            if let Type::TypeRef(prefix, name) = *u.ty(part)
                && u.refinement_named(prefix, name).is_some_and(|i| u.bounds(i).is_some())
            {
                return true;
            }
            let Some(s) = u.sym_of(part) else { return false };
            match u.symbol(s).kind {
                Kind::TypeParam | Kind::Param => true,
                Kind::Val => values,
                Kind::Type => {
                    let info = u.info(s);
                    u.bounds(info).is_some()
                }
                _ => false,
            }
        })
    }
}
