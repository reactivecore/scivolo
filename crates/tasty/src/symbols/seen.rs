// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Member types as seen from a prefix (dotty's `asSeenFrom`).

use super::base_types::MAX_DEPTH;
use super::{Kind, SymbolId, Universe};
use crate::tags::{INLINE, MUTABLE};
use crate::types::{Type, TypeId};

impl Universe {
    /// `t`, a type in class `owner`, as seen from `prefix`, from its `this` for a `super`: the
    /// `this` of `owner`, of its base classes and of its enclosing classes replaced by `prefix`
    /// or the prefix `prefix` gives them, the type parameters of `owner` by the arguments
    /// `prefix` gives them, one a wildcard by the parameter selected on `prefix` (dotty's
    /// `argForParam`), a type member a refinement of `prefix` aliases the alias; in capture sets
    /// too.
    pub fn as_seen_from(&mut self, t: TypeId, prefix: TypeId, owner: SymbolId) -> TypeId {
        let prefix = match *self.ty(prefix) {
            Type::Super(this, _) => this,
            _ => prefix,
        };
        let mut merged = Vec::new();
        let seen = self.map_type_and_kept_sets(t, &mut |u, x| match *u.ty(x) {
            Type::Sym(Some(_), s) if u.is_static_symbol(s) && !u.sees_opaques(s) => Some(x),
            Type::This(c) => {
                let c = u.class_symbol(c)?;
                u.this_seen_from(prefix, owner, c, MAX_DEPTH)
            }
            Type::Sym(Some(p), _) | Type::TypeRef(p, _) if u.this_of(p).is_none() => None,
            _ => {
                let (c, i) = u.class_param(x)?;
                let this_cls = match *u.ty(x) {
                    Type::Sym(Some(p), _) | Type::TypeRef(p, _) => {
                        u.this_of(p).and_then(|t| u.class_symbol(t).filter(|&t| !u.derives_from(t, owner)))
                    }
                    _ => None,
                };
                let prefix = match this_cls {
                    None if u.derives_from(owner, c) => prefix,
                    _ => u.this_seen_from(prefix, owner, this_cls.unwrap_or(c), MAX_DEPTH)?,
                };
                let seen = u.base_type(prefix, c)?;
                let param = u.type_params(c)[i];
                let Some(arg) = u.merged_base_arg(seen, i, u.symbol(param).variance()) else {
                    return matches!(u.ty(seen), Type::Or(..)).then_some(x);
                };
                if u.bounds(arg).is_none() {
                    return Some(arg);
                }
                if matches!(u.ty(seen), Type::And(..) | Type::Or(..)) {
                    merged.push((c, seen));
                    return Some(x);
                }
                Some(u.intern_type(Type::Sym(Some(prefix), param)))
            }
        });
        merged.dedup();
        let seen = merged.into_iter().fold(seen, |t, (c, base)| self.merged_args_approximated(t, c, base));
        self.refined_selects(seen, prefix)
    }

    /// `t` with the type parameters of class `c` replaced by the arguments intersection or union
    /// `base` gives them, a range where one is a type bounds (dotty's `AsSeenFromMap` deriving
    /// a selection as a range); `t` if a parameter has no argument.
    fn merged_args_approximated(&mut self, t: TypeId, c: SymbolId, base: TypeId) -> TypeId {
        let params = self.type_params(c);
        let args: Option<Vec<_>> =
            params.iter().enumerate().map(|(i, &p)| self.merged_base_arg(base, i, self.symbol(p).variance())).collect();
        args.map_or(t, |args| self.subst_approx(t, c, &args))
    }

    /// Whether `t` is a stable path to a value: a skolem, or a reference to an immutable value or
    /// a parameter neither by-name nor inline, through `this`, a package, a type or such a path.
    pub fn is_value_path(&mut self, t: TypeId) -> bool {
        let (pre, s) = match *self.ty(t) {
            Type::Skolem(..) => return true,
            Type::Sym(pre, s) => (pre, s),
            Type::TermRef(pre, _) => match self.resolve_ref(t) {
                Some(s) => (Some(pre), s),
                None => return false,
            },
            _ => return false,
        };
        let stable = match self.symbol(s).kind {
            Kind::Val => !self.symbol(s).flags.has(MUTABLE),
            Kind::Param => {
                let info = self.info(s);
                !self.symbol(s).flags.has(INLINE) && self.by_name(info).is_none()
            }
            _ => false,
        };
        stable
            && pre.is_none_or(|p| match *self.ty(p) {
                Type::This(_) | Type::NoPrefix | Type::Package(_) | Type::PackageName(_) => true,
                Type::Sym(_, c) if !self.symbol(c).kind.is_term() => true,
                term_ref => {
                    let package = matches!(term_ref, Type::TermRef(..))
                        && self.resolve_ref(p).is_some_and(|s| self.symbol(s).kind == Kind::Package);
                    package || self.is_value_path(p)
                }
            })
    }

    /// What `this_cls.this` in class `cls` is as seen from `pre`: `pre` if it is an instance of
    /// `this_cls`, else what it is as seen from the prefix of `pre`'s base type `cls`, in the
    /// class enclosing `cls`; `None` to keep it.
    fn this_seen_from(
        &mut self,
        pre: TypeId,
        cls: SymbolId,
        this_cls: SymbolId,
        depth: u32,
    ) -> Option<TypeId> {
        let depth = depth.checked_sub(1)?;
        let pre_kind = *self.ty(pre);
        if self.symbol(cls).kind == Kind::Package || matches!(pre_kind, Type::NoPrefix) {
            return None;
        }
        let widened = self.widen(pre);
        if self.derives_from(this_cls, cls) && self.base_type(widened, this_cls).is_some() {
            return Some(pre);
        }
        if matches!(pre_kind, Type::Package(_) | Type::PackageName(_)) {
            return None;
        }
        let base = self.base_type(widened, cls)?;
        let outer = self.normalized_prefix(base)?;
        let owner = self.symbol(cls).owner?;
        self.this_seen_from(outer, owner, this_cls, depth)
    }

    /// The prefix of class type `t`, through applications.
    fn normalized_prefix(&mut self, t: TypeId) -> Option<TypeId> {
        match *self.ty(t) {
            Type::Sym(p, _) => p,
            Type::TypeRef(p, _) | Type::TermRef(p, _) => Some(p),
            Type::Applied(tycon, _) => self.normalized_prefix(tycon),
            _ => None,
        }
    }

    /// The argument, a wildcard's bounds among them, that the base type of `prefix`, other than
    /// `this`, gives class type parameter `p` (dotty's `argForParam`).
    pub fn arg_for_param(&mut self, prefix: TypeId, p: SymbolId) -> Option<TypeId> {
        if self.symbol(p).kind != Kind::TypeParam || self.this_of(prefix).is_some() {
            return None;
        }
        let class = self.symbol(p).owner.filter(|&c| self.symbol(c).kind == Kind::Class)?;
        let index = self.type_params(class).iter().position(|&q| q == p)?;
        let widened = self.widen(prefix);
        let base = self.base_type(widened, class)?;
        self.merged_base_arg(base, index, self.symbol(p).variance())
    }

    /// Determines the alias that only `prefix` gives `s`: for a class type parameter its
    /// wildcard's, else the one by which the class of `prefix` overrides an abstract type.
    pub fn alias_through_prefix(&mut self, prefix: TypeId, s: SymbolId) -> Option<TypeId> {
        self.wildcard_param_alias(prefix, s).or_else(|| self.overriding_alias(prefix, s))
    }

    /// Determines the alias `prefix.p` has when the base type of `prefix` gives class type
    /// parameter `p` a wildcard (dotty's `argDenot`): the upper bounds of both for a covariant `p`
    /// without lower bound, as `Any` for `A` of `Option[?]`, the lower bounds for a contravariant
    /// `p` without upper bound; `None` for a bound that depends on the prefix, as the F-bound of
    /// `Template[+T <: Template[T]]`.
    pub fn wildcard_param_alias(&mut self, prefix: TypeId, p: SymbolId) -> Option<TypeId> {
        let arg = self.arg_for_param(prefix, p)?;
        let (arg_lo, arg_hi) = self.bounds(arg)?;
        let info = self.info(p);
        let (lo, hi) = self.bounds(info)?;
        let class = self.symbol(p).owner?;
        let variance = self.symbol(p).variance();
        let builtins = self.defn();
        if variance > 0 && self.class_symbol(lo) == Some(builtins.nothing) {
            return (self.as_seen_from(hi, prefix, class) == hi).then(|| self.glb(arg_hi, hi));
        }
        if variance < 0 && self.class_symbol(hi) == Some(builtins.any) {
            return (self.as_seen_from(lo, prefix, class) == lo).then(|| self.lub(arg_lo, lo));
        }
        None
    }

    /// The type of member `m` of `prefix`; a joint member of an intersection, its joint type.
    pub fn member_info(&mut self, prefix: TypeId, m: SymbolId) -> TypeId {
        self.joint_info(prefix, m).unwrap_or_else(|| self.own_member_info(prefix, m))
    }

    /// The type of member `m` of `prefix` that `m` declares; the `apply` of a dependent function
    /// type, or a term member a refinement narrows, the one its refinement gives.
    pub fn own_member_info(&mut self, prefix: TypeId, m: SymbolId) -> TypeId {
        let compute = |u: &mut Self| u.seen_member_info(prefix, m);
        super::context_memo::remembered(self, |u| &mut u.member_infos, (prefix, m), compute)
    }

    fn seen_member_info(&mut self, prefix: TypeId, m: SymbolId) -> TypeId {
        let info = self.info(m);
        match self.symbol(m).owner {
            Some(owner) if self.symbol(owner).kind == Kind::Class => {
                if let Some(refined) = self.dependent_refinement(prefix, m) {
                    return refined;
                }
                let seen = self.as_seen_from(info, prefix, owner);
                if self.symbol(m).kind.is_term()
                    && let Some(refined) = self.narrowing_refinement(prefix, m, seen)
                {
                    return refined;
                }
                seen
            }
            _ => info,
        }
    }
}
