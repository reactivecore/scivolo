// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! The parts of a type whose companions make up its implicit scope (dotty's `collectParts`).

use super::super::type_ops::TypeOps;
use super::super::wild_approx::selected_prefix;
use tasty::{Kind, SymbolId, Type, TypeId, TypeVars, Universe};

/// The classes and the abstract and opaque types of a type's parts, each with the prefix it is
/// referenced through if it is referenced directly.
#[derive(Default)]
pub struct Parts {
    pub classes: Vec<(SymbolId, Option<TypeId>)>,
    pub anchors: Vec<(SymbolId, Option<TypeId>)>,
    /// The types visited.
    seen: Vec<TypeId>,
}

impl Parts {
    /// The parts of `tpe` and of the type arguments of the parents of their classes.
    pub fn of(ty: &mut TypeOps<'_>, tpe: TypeId) -> Parts {
        let mut parts = Parts::default();
        parts.collect(ty, tpe);
        parts.collect_parent_args(ty);
        parts
    }

    /// Adds the classes of the parts of `tpe` and its abstract, opaque and match alias types: of
    /// its references dealiased up to a match alias and normalized, of the types of its term
    /// references, of the bounds of its type parameters, of the right-hand sides of its match
    /// aliases, and of its prefixes; never of packages or package objects, nor of a member selected on
    /// a type variable, as `x.St` for argument `x: S { type St = A }` of `def q(s: S): In[s.St]`
    /// (dotty's `wildProto`, where that is an unbounded wildcard).
    fn collect(&mut self, ty: &mut TypeOps<'_>, tpe: TypeId) {
        if self.seen.contains(&tpe) || selected_prefix(ty.u, tpe).is_some() {
            return;
        }
        self.seen.push(tpe);
        let tpe = dealias_to_match_alias(ty, tpe);
        let normal = ty.u.normalized(tpe);
        if normal != tpe {
            return self.collect(ty, normal);
        }
        let prefix = match *ty.u.ty(tpe) {
            Type::Sym(p, _) => p,
            Type::TypeRef(p, _) | Type::TermRef(p, _) => Some(p),
            Type::This(c) => return self.collect(ty, c),
            Type::Constant(..) | Type::Str(_) => {
                let widened = ty.u.widen(tpe);
                return self.collect(ty, widened);
            }
            Type::Var(v) => {
                let (lo, hi) = ty.constraint.bounds(v);
                self.collect(ty, lo);
                return self.collect(ty, hi);
            }
            _ => {
                for part in children(ty.u, tpe) {
                    self.collect(ty, part);
                }
                return;
            }
        };
        self.collect_reference(ty, tpe, prefix);
    }

    /// Adds the parts of reference `tpe` through `prefix` as `collect` does: its class, the type
    /// of a term, the bounds of a type parameter, a match alias's right-hand side, an anchor and
    /// the bounds of an abstract or opaque one.
    fn collect_reference(&mut self, ty: &mut TypeOps<'_>, tpe: TypeId, prefix: Option<TypeId>) {
        let Some(sym) = ty.referenced(tpe) else {
            return self.collect_refinement_member(ty, tpe);
        };
        if is_excluded(ty.u, sym) {
            return;
        }
        let match_alias = is_match_alias(ty.u, sym);
        let anchor = match_alias || ty.u.alias_of(sym).is_none();
        let abstract_type = ty.u.symbol(sym).kind == Kind::Type && anchor;
        let class = match ty.u.symbol(sym).is_term() {
            true => {
                let widened = ty.u.widen(tpe);
                if widened != tpe {
                    self.collect(ty, widened);
                }
                None
            }
            false if abstract_type => None,
            false => ty.u.class_symbol(tpe).map(|c| (c, prefix.filter(|_| c == sym))),
        };
        if let Some(c) = class.filter(|&(c, _)| !is_excluded(ty.u, c))
            && !self.classes.contains(&c)
        {
            self.classes.push(c);
        }
        let param = ty.u.symbol(sym).kind == Kind::TypeParam;
        if param || match_alias {
            let info = ty.u.info(sym);
            self.collect(ty, info);
        }
        if abstract_type && !self.anchors.contains(&(sym, prefix)) {
            self.anchors.push((sym, prefix));
        }
        if abstract_type && !match_alias {
            let bounds = ty.u.opaque_upper(tpe).unwrap_or_else(|| ty.u.named_info(prefix, sym));
            self.collect(ty, bounds);
        }
        if let Some(p) = prefix.filter(|_| !param && anchor) {
            self.collect(ty, p);
        }
    }

    /// Adds the parts of the type of `r.code` and of its prefix `r` if `tpe` is such a reference
    /// to a member only a refinement declares, as `r: AnyRef { def code: Code }`.
    fn collect_refinement_member(&mut self, ty: &mut TypeOps<'_>, tpe: TypeId) {
        let Type::TermRef(p, _) = *ty.u.ty(tpe) else { return };
        let widened = ty.u.widen(tpe);
        if widened != tpe {
            self.collect(ty, widened);
        }
        self.collect(ty, p);
    }

    /// Adds the parts of the type arguments of the parents of the classes and of their base
    /// classes, as seen from the classes' prefixes (dotty's `iscopeRefs` of a class's parents);
    /// none for a class of an instance without its prefix.
    fn collect_parent_args(&mut self, ty: &mut TypeOps<'_>) {
        let mut done = Vec::new();
        let mut i = 0;
        while let Some(&class) = self.classes.get(i) {
            let mut pending = vec![class];
            while let Some((c, prefix)) = pending.pop() {
                let owner = ty.u.symbol(c).owner.filter(|&o| ty.u.is_class(o));
                let instance = owner.is_some_and(|o| !ty.u.is_module_class(o));
                if done.contains(&(c, prefix)) || prefix.is_none() && instance {
                    continue;
                }
                done.push((c, prefix));
                for parent in ty.u.parents(c) {
                    let parent = match (prefix, owner) {
                        (Some(p), Some(o)) => ty.u.as_seen_from(parent, p, o),
                        _ => parent,
                    };
                    let tycon = match ty.u.applied(parent).map(|(tycon, args)| (tycon, args.to_vec())) {
                        Some((tycon, args)) => {
                            for arg in args {
                                self.collect(ty, arg);
                            }
                            tycon
                        }
                        None => parent,
                    };
                    let tycon = ty.u.dealias(tycon);
                    let p = match *ty.u.ty(tycon) {
                        Type::Sym(p, _) => p,
                        Type::TypeRef(p, _) => Some(p),
                        _ => continue,
                    };
                    if let Some(s) = ty.referenced(tycon).filter(|&s| ty.u.is_class(s)) {
                        pending.push((s, p));
                    }
                }
            }
            i += 1;
        }
    }
}

/// Follows the aliases in `t` and reduces its applied type lambdas, stopping at a match alias or
/// a match alias applied (dotty's `dealias`, which keeps `MatchAlias` infos).
fn dealias_to_match_alias(ty: &mut TypeOps<'_>, mut t: TypeId) -> TypeId {
    for _ in 0..tasty::MAX_STEPS {
        let tycon = ty.u.applied(t).map_or(t, |(tycon, _)| tycon);
        let next = ty.u.dealias_step(t);
        if next == t || ty.referenced(tycon).is_some_and(|s| is_match_alias(ty.u, s)) {
            return t;
        }
        t = next;
    }
    t
}

/// Whether `s` is an alias of a match type or of a type lambda over one (dotty's `isMatchAlias`).
fn is_match_alias(u: &mut Universe, s: SymbolId) -> bool {
    u.alias_of(s).is_some_and(|a| u.is_match(a))
}

/// The types `t` is built from.
fn children(u: &mut Universe, t: TypeId) -> Vec<TypeId> {
    let mut out = Vec::new();
    u.map_type(t, &mut |_, part| {
        (part != t).then(|| {
            out.push(part);
            part
        })
    });
    out
}

/// Whether `s` is a package, a package object or its class (dotty's `isExcluded`).
pub fn is_excluded(u: &mut Universe, s: SymbolId) -> bool {
    let class = match u.is_module(s) {
        true => u.module_class(s),
        false => Some(s),
    };
    u.symbol(s).is_package() || class.is_some_and(|c| crate::defn::is_named_package_object(u, c))
}
