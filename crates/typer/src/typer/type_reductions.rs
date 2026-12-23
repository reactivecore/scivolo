//! Whether the match types and compile-time operations of type trees reduce, or stay unreduced
//! as dotty keeps them.

use super::Typer;
use crate::ctx::{Ctx, Mode};
use crate::defn::COMPILETIME_OPS;
use crate::tpd::TNodeId;
use syntax::ast::NodeId;
use tasty::tags::{FINAL, OBJECT};
use tasty::{Binder, Kind, Type, TypeId, Universe};

/// How many different types `has_unevaluated_op` looks into, the aliases in one expanded.
const MAX_OP_ALIASES: usize = 256;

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

    /// Tells whether a part of `t`, or of an alias applied in `t`, is an operation dotty may
    /// evaluate and the typer does not: one of an unknown value, as `x.type * y.type` of
    /// `mult(mult(1, 1), 1)`, or of an open type variable. Does not look into the cases of a match
    /// alias; `true` for a type of more than `MAX_OP_ALIASES` aliases.
    pub fn has_unevaluated_op(&mut self, t: TypeId) -> bool {
        let mut pending = vec![self.zonk(t)];
        let mut next = 0;
        while let Some(&t) = pending.get(next) {
            next += 1;
            if next > MAX_OP_ALIASES {
                return true;
            }
            for p in self.type_parts(t) {
                if self.u.applied(p).is_none() {
                    continue;
                }
                if self.is_unevaluated_op(p) {
                    return true;
                }
                let dealiased = self.u.dealias(p);
                let is_match = matches!(self.u.ty(dealiased), Type::Match { .. });
                if dealiased != p && !is_match && !pending.contains(&dealiased) {
                    pending.push(dealiased);
                }
            }
        }
        false
    }

    fn is_unevaluated_op(&mut self, t: TypeId) -> bool {
        let Some((tycon, args)) = self.u.applied(t).map(|(f, a)| (f, a.to_vec())) else { return false };
        let op = self.u.sym_of(tycon).is_some_and(|s| self.u.full_name(s).starts_with(COMPILETIME_OPS));
        let unknown = |u: &mut tasty::Universe, p| matches!(u.ty(p), Type::Skolem(..) | Type::Var(_));
        op && self.u.try_normalize(t).is_none()
            && args.into_iter().any(|a| self.u.any_part_mut(a, &mut |u, p| unknown(u, p)))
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

    /// Whether `t` is a closed match type whose selector matches none of its cases (dotty's
    /// `NoMatches`), as `M[Boolean]` with only `case Int`, `Tuple.Head[EmptyTuple]` or
    /// `g.Wrap[String]` of a parameter `g`.
    pub fn matches_no_case(&mut self, t: TypeId) -> bool {
        self.is_closed_match(t) && self.u.matches_no_case(t)
    }

    /// Whether `t` is a match type that, dealiased, refers to no type parameter, parameter or type
    /// with distinct bounds, and to no capture of an enclosing case, as `Tuple.Elem[xs, n]` in a
    /// case body.
    pub fn is_closed_match(&mut self, t: TypeId) -> bool {
        if has_free_param(&self.u, t, &mut Vec::new()) {
            return false;
        }
        let dealiased = self.u.dealias(t);
        let open = self.u.any_part_mut(dealiased, &mut |u, part| {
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
        matches!(self.u.ty(dealiased), Type::Match { .. }) && !open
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

/// Whether `t` refers to a parameter of a lambda, method or case outside it, given the binders of
/// those enclosing it in `t` so far, `scope`.
fn has_free_param(u: &Universe, t: TypeId, scope: &mut Vec<Binder>) -> bool {
    match *u.ty(t) {
        Type::Param(binder, _) => !scope.contains(&binder),
        Type::Lambda { binder, .. } | Type::Poly { binder, .. } | Type::Method { binder, .. } => {
            scope.push(binder);
            let free = u.parts(t).any(|p| has_free_param(u, p, scope));
            scope.pop();
            free
        }
        _ => u.parts(t).any(|p| has_free_param(u, p, scope)),
    }
}
