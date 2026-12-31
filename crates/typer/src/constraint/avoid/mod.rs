// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//! Bounds without the local symbols defined after a variable (dotty's `LevelAvoidMap`).

mod applied;
mod classes;
mod escape;
mod variables;

use super::levels::LOCAL_REF_DEPTH;
use super::unify::meet;
use super::{At, Constraint};
use crate::typer::avoid::class_param::class_param_bounds;
use crate::typer::zonk::zonked;
use classes::declares_members;
pub use escape::Escape;
use tasty::{ANY, Kind, NOTHING, Type, TypeId, Universe};

impl Constraint {
    /// `t` at variance `v` without the local symbols defined since `at`: where covariant, a
    /// local class replaced by its parents, or by its `class_bound` if it declares members, a
    /// local value or method by its type, a class member of a local value selected on the value's
    /// type, a variable nested more deeply than `at` whose bounds refer to one by a new variable
    /// above it made `at` (dotty's `legalVar`); where contravariant, such a variable by one below it, a local value or method by
    /// the singleton type it has, avoided, else by `Nothing`; a type member of a local value by its alias, or by its bound where not
    /// invariant, an application of one by its alias, or by its upper bound applied where
    /// covariant; an invariant argument by the wildcard of its avoided bounds where covariant; a
    /// flexible type `T?` by `T` avoided, flexible; where covariant, the type of a value refinement
    /// (`{ def b: B }`) avoided, a type refinement by an alias without another such type dropped; the body of a type lambda avoided; a type member of a variable, also applied, by the
    /// member of the variable avoided at a nonnegative variance (dotty's prefix of `mapOver`), where
    /// covariant one of a variable for a method's parameter (`?k.T`) as that of the argument.
    /// An application of an alias, match alias, abstract type or type parameter as
    /// `avoided_applied` gives it, an applied variable with its variable arguments (`?CC[?A]`) at
    /// variance 0; a type member referred to by name, as an inherited one in TASTy, as that member.
    /// `None` if another such symbol remains.
    pub fn avoided(&mut self, u: &mut Universe, t: TypeId, at: At, v: i32) -> Option<TypeId> {
        if !self.refers_to_local(u, t, at, LOCAL_REF_DEPTH) {
            return Some(t);
        }
        let ty = match *u.ty(t) {
            Type::TypeRef(pre, _) => Type::Sym(Some(pre), u.resolve_ref(t)?),
            ty => ty,
        };
        match ty {
            Type::Var(x) => match self.vars[x.0 as usize].instance {
                Some(i) => self.avoided(u, i, at, v),
                None if v > 0 => self.above_at(u, x, at),
                None if v == 0 => self.unified_at(u, x, at),
                None => self.below_at(u, x, at),
            },
            Type::Applied(tycon, args) if self.selects_on_open_var(u, tycon) => {
                let args = u.types_of(args).to_vec();
                if args.iter().any(|&a| self.refers_to_local(u, a, at, LOCAL_REF_DEPTH)) {
                    return None;
                }
                let tycon = self.avoided(u, tycon, at, v)?;
                Some(u.intern_applied(tycon, &args))
            }
            Type::Applied(tycon, args) if self.is_open_var(u, tycon) => {
                let mut out = vec![tycon];
                out.extend_from_slice(u.types_of(args));
                for a in &mut out {
                    if self.refers_to_local(u, *a, at, LOCAL_REF_DEPTH) {
                        *a = self.is_open_var(u, *a).then(|| self.avoided(u, *a, at, 0)).flatten()?;
                    }
                }
                Some(u.intern_applied(out[0], &out[1..]))
            }
            _ if v > 0
                && let Some(member) = self.member_of_argument(u, t)
                && let Some(avoided) = self.avoided(u, member, at, v) =>
            {
                Some(avoided)
            }
            Type::Sym(Some(pre), s) if self.is_open_var(u, pre) => {
                let pre = self.avoided(u, pre, at, v.max(0))?;
                Some(u.intern_type(Type::Sym(Some(pre), s)))
            }
            Type::Sym(Some(pre), _) if self.leveled_skolem(u, pre, at) => Some(t),
            Type::Applied(tycon, _)
                if self.is_type_member_or_param(u, tycon)
                    && !self.refers_to_local(u, tycon, at, LOCAL_REF_DEPTH) =>
            {
                self.avoided_applied(u, t, at, v)
            }
            Type::Applied(tycon, _) if u.class_symbol(tycon).is_none() || u.dealias(t) != t => {
                let dealiased = u.dealias(t);
                if dealiased == t { None } else { self.avoided(u, dealiased, at, v) }
            }
            Type::Applied(tycon, args)
                if v > 0
                    && let Some(bound) = self.local_class_bound(u, tycon) =>
            {
                let args = u.types_of(args).to_vec();
                let applied = u.intern_applied(bound, &args);
                let reduced = u.beta_reduced(applied);
                if reduced == applied { None } else { self.avoided(u, reduced, at, v) }
            }
            Type::Applied(tycon, args)
                if v > 0
                    && self.refers_to_local(u, tycon, at, LOCAL_REF_DEPTH)
                    && let args = u.types_of(args).to_vec()
                    && let Some(upper) = u.expand_upper(tycon, &args) =>
            {
                self.avoided(u, upper, at, v)
            }
            Type::Sym(Some(pre), s) if !self.is_local_since(u, s, at) => match u.symbol(s).kind {
                Kind::Class if v > 0 => {
                    if let Some(pre) = self.avoided_prefix(u, pre, at, v) {
                        return Some(u.intern_type(Type::Sym(Some(pre), s)));
                    }
                    let widened = u.widen(pre);
                    let selected = u.intern_type(Type::Sym(Some(widened), s));
                    if widened == pre { None } else { self.avoided(u, selected, at, v) }
                }
                Kind::Type => {
                    let dealiased = u.dealias(t);
                    if dealiased != t {
                        return self.avoided(u, dealiased, at, v);
                    }
                    let info = u.member_info(pre, s);
                    match u.bounds(info) {
                        Some((_, hi)) if v > 0 => self.avoided_member_bound(u, (s, hi), at, v),
                        Some((lo, _)) if v < 0 => self.avoided_member_bound(u, (s, lo), at, v),
                        _ => None,
                    }
                }
                Kind::TypeParam => {
                    let (lo, hi) = class_param_bounds(u, pre, s)?;
                    match v {
                        1 => self.avoided(u, hi, at, v),
                        -1 => self.avoided(u, lo, at, v),
                        _ => None,
                    }
                }
                _ if v > 0 => self.widened(u, t, at, v),
                _ => None,
            },
            Type::Sym(None, s) if matches!(u.symbol(s).kind, Kind::Type | Kind::TypeParam) => {
                let info = u.info(s);
                let info = u.lambda_bounds(info);
                match *u.ty(info) {
                    Type::Alias(a) => self.avoided(u, a, at, v),
                    Type::Lambda { .. } if !self.refers_to_local(u, info, at, LOCAL_REF_DEPTH) => Some(info),
                    Type::Bounds(_, hi) if v > 0 => self.avoided_bound(u, (s, hi), at, v),
                    Type::Bounds(lo, _) if v < 0 => self.avoided_bound(u, (s, lo), at, v),
                    _ => None,
                }
            }
            Type::Sym(_, s) if v > 0 => match u.symbol(s).kind {
                Kind::Class if u.in_method_or_value(s) => {
                    let bound = match declares_members(u, s) || !u.type_params(s).is_empty() {
                        true => *self.class_bounds.get(&s)?,
                        false => u.parents(s).into_iter().fold(ANY, |acc, p| meet(u, acc, p)),
                    };
                    self.avoided(u, bound, at, v)
                }
                Kind::Val | Kind::Param | Kind::Def => self.widened(u, t, at, v),
                _ => None,
            },
            Type::Sym(_, s) if v < 0 && matches!(u.symbol(s).kind, Kind::Val | Kind::Param | Kind::Def) => {
                let info = u.widen_once(t)?;
                let info = u.by_name(info).unwrap_or(info);
                let info = u.dealias(info);
                if crate::typer::avoid::is_path(u, info) {
                    self.avoided(u, info, at, v)
                } else {
                    Some(NOTHING)
                }
            }
            Type::Applied(tycon, args) => self.avoided_class_args(u, tycon, args, at, v),
            Type::Refined(parent, name, info) => {
                let parent = self.avoided(u, parent, at, v)?;
                let info_ty = *u.ty(info);
                let info = match info_ty {
                    _ if !self.refers_to_local(u, info, at, LOCAL_REF_DEPTH) => info,
                    Type::Alias(member) if v > 0 => match self.avoided_exactly(u, member, at) {
                        Some(member) => u.intern_type(Type::Alias(member)),
                        None => return Some(parent),
                    },
                    Type::Bounds(lo, hi) if v > 0 => {
                        let (lo, hi) = (self.avoided(u, lo, at, -1)?, self.avoided(u, hi, at, 1)?);
                        u.intern_type(Type::Bounds(lo, hi))
                    }
                    Type::ByName(r) if v > 0 => {
                        let r = self.avoided(u, r, at, v)?;
                        u.intern_type(Type::ByName(r))
                    }
                    Type::Alias(_) | Type::Bounds(..) | Type::Method { .. } | Type::Poly { .. } => {
                        return None;
                    }
                    _ if v > 0 => self.avoided(u, info, at, v)?,
                    _ => return None,
                };
                Some(u.intern_type(Type::Refined(parent, name, info)))
            }
            Type::And(a, b) => {
                let (a, b) = (self.avoided(u, a, at, v)?, self.avoided(u, b, at, v)?);
                Some(meet(u, a, b))
            }
            Type::Lambda { .. } => self.avoided_lambda(u, t, at, v),
            Type::Flexible(a) => {
                let a = self.avoided(u, a, at, v)?;
                Some(u.flexible(a))
            }
            Type::Or(a, b, soft) => {
                let (a, b) = (self.avoided(u, a, at, v)?, self.avoided(u, b, at, v)?);
                Some(u.intern_type(Type::Or(a, b, soft)))
            }
            _ => None,
        }
    }

    /// Tells whether `pre` is an argument without a path, or a variable instantiated to one, whose
    /// type refers to no local symbol defined since `at` once its variables are made `at`, as
    /// `W[?T]` of `x.St` for `x: W[?T]` (dotty's `mapOver` of a `SkolemType`).
    fn leveled_skolem(&mut self, u: &mut Universe, pre: TypeId, at: At) -> bool {
        let pre = zonked(u, self, pre, false);
        let Type::Skolem(_, info) = *u.ty(pre) else { return false };
        self.leveled(u, info, at) && !self.refers_to_local(u, info, at, LOCAL_REF_DEPTH)
    }

    /// Value reference `t` widened and dealiased, a match type reduced or kept as the application
    /// of its alias, then `avoided`; a class type parameter selected on a path (`x.B`) is kept for
    /// `avoided` to bound (dotty's `tryWiden` with the member's info).
    fn widened(&mut self, u: &mut Universe, t: TypeId, at: At, v: i32) -> Option<TypeId> {
        let widened = u.widen(t);
        let widened = u.by_name(widened).unwrap_or(widened);
        let class_param =
            matches!(*u.ty(widened), Type::Sym(Some(_), s) if u.symbol(s).kind == Kind::TypeParam);
        let dealiased = if class_param { widened } else { u.dealias(widened) };
        let widened = match u.ty(dealiased) {
            Type::Match { .. } => u.try_normalize(dealiased).unwrap_or(widened),
            _ => dealiased,
        };
        if widened == t { None } else { self.avoided(u, widened, at, v) }
    }
}
