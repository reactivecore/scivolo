// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The aliases type references name, seen from their prefixes (dotty's `TypeRef.info` of an
//! alias as `dealias` follows it).

use super::refinement_meets::RefinedAlias;
use super::{Type, TypeId};
use crate::approx::Approx;
use crate::symbols::Budgets;
use crate::{Kind, Universe};
use rustc_hash::FxHashSet;

/// How many class type parameter aliases, one inside another, `acyclic_aliases` follows.
const MAX_ALIAS_WALK: usize = 256;

/// The refusal of a type `acyclic_aliases` finds cyclic.
pub const CYCLIC_ALIASES: &str = "type with cyclic wildcard parameter aliases";

/// The refusal of a unit in which `referenced_alias` refused to follow an alias.
pub const ALIASES_TOO_DEEP: &str = "type member aliases cyclic through paths";

impl Universe {
    /// Determines the right-hand side of the type alias that reference `t` names, seen from its
    /// prefix: an alias in a refinement of the prefix (`C { type T = Int }`), an opaque type seen
    /// from inside its scope, a plain alias, or the alias by which the prefix's class overrides an
    /// abstract type member. `None` for classes and abstract types, and, with
    /// `aliases_exhausted` set, inside `Budgets::MAX_NESTED_ALIASES` calls; once set, `None`
    /// inside any.
    pub fn referenced_alias(&mut self, t: TypeId) -> Option<TypeId> {
        if self.budgets.alias_depth >= Budgets::MAX_NESTED_ALIASES
            || (self.budgets.aliases_exhausted && self.budgets.alias_depth > 0)
        {
            self.budgets.aliases_exhausted = true;
            return None;
        }
        self.budgets.alias_depth += 1;
        let alias = self.referenced_alias_within(t);
        self.budgets.alias_depth -= 1;
        alias
    }

    /// Follows the alias `referenced_alias` determines.
    fn referenced_alias_within(&mut self, t: TypeId) -> Option<TypeId> {
        let (prefix, s) = match *self.ty(t) {
            Type::Sym(p, s) => (p, s),
            Type::TypeRef(p, n) => match self.resolve_ref(t) {
                Some(s) => (Some(p), s),
                None => return self.refinement_named(p, n).and_then(|i| self.type_alias(i)),
            },
            _ => return None,
        };
        if self.symbol(s).kind == Kind::Class {
            return None;
        }
        match prefix.map_or(RefinedAlias::None, |p| self.refined_alias(p, s)) {
            RefinedAlias::To(alias) => return Some(alias),
            RefinedAlias::Bounds => return None,
            RefinedAlias::None => {}
        }
        if prefix.is_some_and(|p| self.is_hidden_private(s, p)) {
            return None;
        }
        let alias = match self.visible_opaque_alias(s, prefix) {
            Some(a) => a,
            None => match self.alias_of(s) {
                Some(a) => a,
                None => return self.alias_through_prefix(prefix?, s),
            },
        };
        let owner = self.symbol(s).owner?;
        Some(match prefix {
            Some(p) if self.symbol(owner).kind == Kind::Class => {
                if self.alias_ranged_on_this(alias, p, owner).is_some() {
                    return None;
                }
                let seen = self.as_seen_from(alias, p, owner);
                let seen = self.singletons_for_terms_of(seen, p);
                match self.terms_approximated(seen, p, 0) {
                    Approx::Exact(a) => a,
                    Approx::Range(..) => return None,
                }
            }
            _ => alias,
        })
    }

    /// Checks that following, part by part, the aliases that wildcards give the class type
    /// parameters selected in `t` never comes back to a parameter it is following, as `x.T`
    /// aliasing `Template[x.T]` for `x: Template[?]` and `trait Template[+T <: Template[T]]`
    /// does (where dotty's `isFullyDefined` overflows): `t`, else `CYCLIC_ALIASES`, also for more
    /// than `MAX_ALIAS_WALK` parameters followed.
    pub fn acyclic_aliases(&mut self, t: TypeId) -> Result<TypeId, &'static str> {
        let mut acyclic = FxHashSet::default();
        match self.cyclic_from(t, &mut Vec::new(), &mut acyclic) {
            true => Err(CYCLIC_ALIASES),
            false => Ok(t),
        }
    }

    /// Whether the walk of `acyclic_aliases` comes back from `t`, reached through `path`.
    fn cyclic_from(&mut self, t: TypeId, path: &mut Vec<TypeId>, acyclic: &mut FxHashSet<TypeId>) -> bool {
        if acyclic.contains(&t) {
            return false;
        }
        if path.contains(&t) || path.len() >= MAX_ALIAS_WALK {
            return true;
        }

        let alias = match *self.ty(t) {
            Type::Sym(Some(prefix), p) => self.wildcard_param_alias(prefix, p),
            _ => None,
        };
        let cyclic = if let Some(alias) = alias {
            path.push(t);
            let cyclic = self.cyclic_from(alias, path, acyclic);
            path.pop();
            cyclic
        } else {
            let parts: Vec<TypeId> = self.parts(t).collect();
            parts.into_iter().any(|p| self.cyclic_from(p, path, acyclic))
        };

        if !cyclic {
            acyclic.insert(t);
        }
        cyclic
    }

    /// Replaces in `t` each term selected on `prefix`, a type that is not a path, by the
    /// singleton type its type dealiases to: `C[A, E].tail` by `Empty.type` for `tail: B` and
    /// `type E = Empty.type` (dotty's `tryWiden` in `AsSeenFromMap` with an unstable prefix); a
    /// type member selected on another such term by the alias the term's type gives it:
    /// `C[A, Single[String]].tail.Append[X]` by `Cons[String, Empty.Append[X]]`. Other such terms
    /// stay.
    pub fn singletons_for_terms_of(&mut self, t: TypeId, prefix: TypeId) -> TypeId {
        if self.widen_once(prefix).is_some() {
            return t;
        }
        self.map_type(t, &mut |u, part| {
            if let Type::Applied(tycon, args) = *u.ty(part)
                && let Some(alias) = u.member_alias_of_term_type(tycon, prefix)
            {
                let args: Vec<TypeId> = u.types_of(args).to_vec();
                let args: Vec<TypeId> =
                    args.into_iter().map(|a| u.singletons_for_terms_of(a, prefix)).collect();
                let applied = u.intern_applied(alias, &args);
                return Some(u.beta_reduced(applied));
            }
            if let Some(alias) = u.member_alias_of_term_type(part, prefix) {
                return Some(alias);
            }
            let on_prefix = match *u.ty(part) {
                Type::Sym(Some(p), s) => p == prefix && u.symbol(s).kind.is_term(),
                Type::TermRef(p, _) => p == prefix,
                _ => false,
            };
            if !on_prefix {
                return None;
            }
            let widened = u.widen_once(part)?;
            let info = u.dealias(widened);
            u.widen_once(info).is_some().then_some(info)
        })
    }

    /// The alias of type member `t`, `prefix.x.T` with `prefix` a type that is not a path, that
    /// the type of `x` gives `T` if it is no singleton (dotty's `tryWiden` of a range prefix).
    fn member_alias_of_term_type(&mut self, t: TypeId, prefix: TypeId) -> Option<TypeId> {
        let Type::Sym(Some(term), s) = *self.ty(t) else { return None };
        let Type::Sym(Some(p), x) = *self.ty(term) else { return None };
        if p != prefix || self.symbol(s).kind != Kind::Type || !self.symbol(x).kind.is_term() {
            return None;
        }
        let widened = self.widen_once(term)?;
        let info = self.dealias(widened);
        if self.widen_once(info).is_some() {
            return None;
        }
        let projection = self.intern_type(Type::Sym(Some(info), s));
        let alias = self.referenced_alias(projection)?;
        Some(self.singletons_for_terms_of(alias, info))
    }
}
