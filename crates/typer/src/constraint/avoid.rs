// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//! Bounds without the local symbols defined after a variable (dotty's `LevelAvoidMap`).

use super::levels::LOCAL_REF_DEPTH;
use super::unify::meet;
use super::{At, Constraint};
use names::nme;
use tasty::tags::PRIVATE;
use tasty::{ANY, Kind, NOTHING, SymbolId, Type, TypeId, TypeVars, Universe, VarId};

impl Constraint {
    /// Whether a local symbol escaped into the bound of a variable made before it.
    pub fn escaped(&self) -> bool {
        self.escaped
    }

    /// `t` at variance `v` without the local symbols defined since `at`: where covariant, a
    /// local class without members of its own replaced by its parents, a local value or method by
    /// its type, a class member of a local value selected on the value's type, a variable nested
    /// more deeply than `at` whose bounds refer to one by a new variable above it made `at` (dotty's
    /// `legalVar`); where contravariant, such a variable by one below it, a local value or method by
    /// the singleton type it has, avoided, else by `Nothing`; a type member of a local value by its alias, or by its bound where not
    /// invariant, an application of one by its alias, or by its upper bound applied where
    /// covariant; an invariant argument by the wildcard of its avoided bounds where covariant; a
    /// flexible type `T?` by `T` avoided, flexible; a type member of a variable, also applied, by the
    /// member of the variable avoided at a nonnegative variance (dotty's prefix of `mapOver`).
    /// The arguments of an applied abstract or match type member of a path (`p.M[?X]`), and an
    /// applied variable with its variable arguments (`?CC[?A]`), at variance 0. `None` if another
    /// such symbol remains, also in those arguments (`p.M[x.type]`), or in the arguments of
    /// another applied alias of a path.
    pub fn avoided(&mut self, u: &mut Universe, t: TypeId, at: At, v: i32) -> Option<TypeId> {
        if !self.refers_to_local(u, t, at, LOCAL_REF_DEPTH) {
            return Some(t);
        }
        let ty = *u.ty(t);
        match ty {
            Type::Var(x) => match self.vars[x.0 as usize].instance {
                Some(i) => self.avoided(u, i, at, v),
                None if v > 0 => {
                    let above = self.fresh_at(u, at);
                    self.add_upper(u, x, above).then_some(above)
                }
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
            Type::Sym(Some(pre), s) if self.is_open_var(u, pre) => {
                let pre = self.avoided(u, pre, at, v.max(0))?;
                Some(u.intern_type(Type::Sym(Some(pre), s)))
            }
            Type::Applied(tycon, args)
                if matches!(*u.ty(tycon), Type::Sym(Some(_), s) if u.symbol(s).kind == Kind::Type)
                    && !self.refers_to_local(u, tycon, at, LOCAL_REF_DEPTH) =>
            {
                let dealiased = u.dealias(t);
                if dealiased != t && !matches!(u.ty(dealiased), Type::Match { .. }) {
                    return None;
                }
                let args = u.types_of(args).to_vec();
                let mut out = Vec::with_capacity(args.len());
                for a in args {
                    out.push(self.avoided(u, a, at, 0)?);
                }
                Some(u.intern_applied(tycon, &out))
            }
            Type::Applied(tycon, _) if u.class_symbol(tycon).is_none() || u.dealias(t) != t => {
                let dealiased = u.dealias(t);
                if dealiased == t { None } else { self.avoided(u, dealiased, at, v) }
            }
            Type::Applied(tycon, args)
                if v > 0
                    && self.refers_to_local(u, tycon, at, LOCAL_REF_DEPTH)
                    && let args = u.types_of(args).to_vec()
                    && let Some(upper) = u.expand_upper(tycon, &args) =>
            {
                self.avoided(u, upper, at, v)
            }
            Type::Sym(Some(pre), s) if !self.is_local_since(u, s, at.born) => match u.symbol(s).kind {
                Kind::Class if v > 0 => {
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
                        Some((_, hi)) if v > 0 => self.avoided(u, hi, at, v),
                        Some((lo, _)) if v < 0 => self.avoided(u, lo, at, v),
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
            Type::Sym(None, s) if u.symbol(s).kind == Kind::Type => {
                let info = u.info(s);
                match *u.ty(info) {
                    Type::Alias(a) => self.avoided(u, a, at, v),
                    Type::Bounds(_, hi) if v > 0 => self.avoided(u, hi, at, v),
                    Type::Bounds(lo, _) if v < 0 => self.avoided(u, lo, at, v),
                    _ => None,
                }
            }
            Type::Sym(_, s) if v > 0 => match u.symbol(s).kind {
                Kind::Class if u.in_method_or_value(s) && !declares_members(u, s) => {
                    let parents = u.parents(s).into_iter().fold(ANY, |acc, p| meet(u, acc, p));
                    self.avoided(u, parents, at, v)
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
            Type::Applied(tycon, args) => {
                let class = u.class_symbol(tycon)?;
                let variances = u.variances(class);
                if variances.len() != u.types_of(args).len()
                    || self.refers_to_local(u, tycon, at, LOCAL_REF_DEPTH)
                {
                    return None;
                }
                let mut out = Vec::with_capacity(variances.len());
                for (i, &pv) in variances.iter().enumerate() {
                    let a = u.types_of(args)[i];
                    if pv == 0 && self.is_open_var(u, a) {
                        out.push(self.avoided(u, a, at, 0)?);
                        continue;
                    }
                    if pv == 0 && self.refers_to_local(u, a, at, LOCAL_REF_DEPTH) {
                        let (bounds, wildcard) = match u.bounds(a) {
                            Some(bounds) => (bounds, true),
                            None => ((a, a), false),
                        };
                        let lo = self.avoided(u, bounds.0, at, -1)?;
                        let hi = self.avoided(u, bounds.1, at, 1)?;
                        match (wildcard, lo == hi) {
                            (false, true) => out.push(lo),
                            (false, false) if v <= 0 => return None,
                            _ => out.push(u.intern_type(Type::Bounds(lo, hi))),
                        }
                        continue;
                    }
                    out.push(self.avoided(u, a, at, v * i32::from(pv))?);
                }
                Some(u.intern_applied(tycon, &out))
            }
            Type::Refined(parent, name, info) => {
                let parent = self.avoided(u, parent, at, v)?;
                let info_ty = *u.ty(info);
                let info = match info_ty {
                    _ if !self.refers_to_local(u, info, at, LOCAL_REF_DEPTH) => info,
                    Type::Alias(_) if v > 0 => return Some(parent),
                    Type::Bounds(lo, hi) if v > 0 => {
                        let (lo, hi) = (self.avoided(u, lo, at, -1)?, self.avoided(u, hi, at, 1)?);
                        u.intern_type(Type::Bounds(lo, hi))
                    }
                    _ => return None,
                };
                Some(u.intern_type(Type::Refined(parent, name, info)))
            }
            Type::And(a, b) => {
                let (a, b) = (self.avoided(u, a, at, v)?, self.avoided(u, b, at, v)?);
                Some(meet(u, a, b))
            }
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

    /// A variable made `at` below `x`, nested more deeply: the one an earlier call gave if it is
    /// `x`'s lower bound, else a fresh one (dotty's `legalVar` at a negative variance).
    fn below_at(&mut self, u: &mut Universe, x: VarId, at: At) -> Option<TypeId> {
        let lo = self.vars[x.0 as usize].lo;
        if let Some(w) = u.var(lo)
            && self.vars[w.0 as usize].instance.is_none()
            && self.vars[w.0 as usize].at.nesting <= at.nesting
        {
            return Some(lo);
        }
        let below = self.fresh_at(u, at);
        self.add_lower(u, x, below).then_some(below)
    }

    /// Whether `t` is a type member selected on a variable without instance.
    fn selects_on_open_var(&self, u: &Universe, t: TypeId) -> bool {
        matches!(*u.ty(t), Type::Sym(Some(pre), _) if self.is_open_var(u, pre))
    }

    /// Value reference `t` widened and dealiased, then `avoided`.
    fn widened(&mut self, u: &mut Universe, t: TypeId, at: At, v: i32) -> Option<TypeId> {
        let widened = u.widen(t);
        let widened = u.by_name(widened).unwrap_or(widened);
        let widened = u.dealias(widened);
        if widened == t { None } else { self.avoided(u, widened, at, v) }
    }
}

/// The bounds of class type parameter `p` selected on `pre`: those of the wildcard argument
/// `pre`'s type gives it, the argument itself from both sides otherwise.
fn class_param_bounds(u: &mut Universe, pre: TypeId, p: SymbolId) -> Option<(TypeId, TypeId)> {
    let selected = u.intern_type(Type::Sym(Some(pre), p));
    let arg = crate::typer::seen_from::class_param_arg(u, selected)?;
    Some(u.bounds(arg).unwrap_or((arg, arg)))
}

/// Whether class `c` declares a member other than its constructor and private ones.
fn declares_members(u: &Universe, c: SymbolId) -> bool {
    u.symbol(c).decls.iter().any(|&d| {
        let s = u.symbol(d);
        s.name != nme::CONSTRUCTOR && !s.flags.has(PRIVATE)
    })
}
