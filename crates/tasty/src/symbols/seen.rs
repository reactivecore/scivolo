// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Member types as seen from a prefix (dotty's `asSeenFrom`).

use super::base_types::MAX_DEPTH;
use super::{Kind, SymbolId, Universe};
use crate::tags::{INLINE, MUTABLE, OPAQUE};
use crate::types::{Type, TypeId};

impl Universe {
    /// `t`, a type in class `owner`, as seen from `prefix`, from its `this` for a `super`, from its
    /// package object for a package whose package object derives from `owner`: the
    /// `this` of `owner`, of its base classes and of its enclosing classes replaced by `prefix`
    /// or the prefix `prefix` gives them, the type parameters of `owner` by the arguments
    /// `prefix` gives them, one a wildcard by the parameter selected on `prefix` (dotty's
    /// `argForParam`), a type member a refinement of `prefix` aliases the alias; in capture sets
    /// too; `t` itself in a package or static object that sees no opaque types (dotty's
    /// `membersNeedAsSeenFrom`).
    pub fn as_seen_from(&mut self, t: TypeId, prefix: TypeId, owner: SymbolId) -> TypeId {
        let opaques = self.symbol(owner).flags.has(OPAQUE) || self.sees_opaques(owner);
        if self.is_static_owner(owner) && !opaques {
            return t;
        }
        let prefix = match *self.ty(prefix) {
            Type::Super(this, _) => this,
            Type::This(p) if let Some(pkg) = self.package_of(p) => {
                self.package_object_ref(p, pkg, owner).unwrap_or(prefix)
            }
            _ => match self.package_of(prefix) {
                Some(pkg) => self.package_object_ref(prefix, pkg, owner).unwrap_or(prefix),
                None => prefix,
            },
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
                if merged.iter().any(|&(d, _)| d == c) {
                    return Some(x);
                }
                if matches!(u.ty(seen), Type::And(..) | Type::Or(..))
                    && let Some(args) = u.merged_base_args(c, seen)
                {
                    merged.push((c, args));
                    return Some(x);
                }
                Some(u.intern_type(Type::Sym(Some(prefix), param)))
            }
        });
        let seen = merged.into_iter().fold(seen, |t, (c, args)| self.subst_approx(t, c, &args));
        self.refined_selects(seen, prefix)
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
    /// `this_cls` or a type variable without instance of class `cls`, as `X0 >: T` of `getClass`
    /// on `x: T`, what it is as seen from `pre.package` for a package `pre`, else as seen from the
    /// prefix of `pre`'s base type `cls`, in the class enclosing `cls`; `None` to keep it.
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
        let open_var = this_cls == cls && self.var(pre).is_some();
        if self.derives_from(this_cls, cls) && (open_var || self.base_type(widened, this_cls).is_some()) {
            return Some(pre);
        }
        if let Type::Package(pkg) = pre_kind {
            let object = self.package_object_ref(pre, pkg, this_cls)?;
            return self.this_seen_from(object, cls, this_cls, depth);
        }
        if matches!(pre_kind, Type::PackageName(_)) || self.package_of(pre).is_some() {
            return None;
        }
        let base = self.base_type(widened, cls)?;
        let outer = self.normalized_prefix(base)?;
        let owner = self.symbol(cls).owner?;
        self.this_seen_from(outer, owner, this_cls, depth)
    }

    /// Determines the reference to the package object of package `pre` (`pkg`) if its class
    /// derives from `cls`.
    fn package_object_ref(&mut self, pre: TypeId, pkg: SymbolId, cls: SymbolId) -> Option<TypeId> {
        let module = self.package_module(pkg)?;
        let class = self.module_class(module)?;
        self.derives_from(class, cls).then(|| self.intern_type(Type::Sym(Some(pre), module)))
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
    /// `p` without upper bound; the bound of `p` as seen from `prefix`, as `Template[x.T]` for
    /// `x.T` of `x: Template[?]` and `Template[+T <: Template[T]]`; none for `prefix.p` inside
    /// its own computation, as `x.N` of `x: Node[? <: Node[?]]` in `Node[?] & Node[x.N]`.
    pub fn wildcard_param_alias(&mut self, prefix: TypeId, p: SymbolId) -> Option<TypeId> {
        if self.wildcard_aliasing.contains(&(prefix, p)) {
            return None;
        }
        self.wildcard_aliasing.push((prefix, p));
        let alias = self.wildcard_param_alias_once(prefix, p);
        self.wildcard_aliasing.pop();
        alias
    }

    fn wildcard_param_alias_once(&mut self, prefix: TypeId, p: SymbolId) -> Option<TypeId> {
        let arg = self.arg_for_param(prefix, p)?;
        let (arg_lo, arg_hi) = self.bounds(arg)?;
        let info = self.info(p);
        let (lo, hi) = self.bounds(info)?;
        let class = self.symbol(p).owner?;
        let variance = self.symbol(p).variance();
        let builtins = self.defn();
        if variance > 0 && self.class_symbol(lo) == Some(builtins.nothing) {
            let hi = self.as_seen_from(hi, prefix, class);
            return Some(self.glb(arg_hi, hi));
        }
        if variance < 0 && self.class_symbol(hi) == Some(builtins.any) {
            let lo = self.as_seen_from(lo, prefix, class);
            return Some(self.lub(arg_lo, lo));
        }
        None
    }
}
