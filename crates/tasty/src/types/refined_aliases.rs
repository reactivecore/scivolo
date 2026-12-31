// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Type members replaced by the aliases refinements of their prefixes give them.

use super::{Type, TypeId};
use crate::{Kind, Universe};

/// How many steps dealiasing through refinements takes at most.
const MAX_STEPS: u32 = 64;

impl Universe {
    /// The alias the outermost alias refinement of `name` in `t` gives it, through skolems,
    /// annotations and type aliases, applied ones too, as `Aux[T, P, P]` of
    /// `type Aux[T, P, R0] = Validate[T, P] { type R = R0 }` (dotty's `lookupRefined`; through an
    /// applied alias `findMember`'s `AppliedType` case, its `superType` or `goApplied`, with
    /// `goRefined` keeping the alias refinement).
    pub fn lookup_refined(&mut self, t: TypeId, name: &str) -> Option<TypeId> {
        self.refined_alias_in(t, name, true)
    }

    /// Determines the alias that replaces the selection of `name` on `prefix`, `lookup_refined` but
    /// for a member only an applied type alias refines: `x.R` of `x: Aux[Int]` with
    /// `type Aux[B] = G { type R = B }` stays a selection (dotty's `lookupRefined`, which has no case
    /// for an `AppliedType`, as `derivedSelect` asks it).
    pub fn selected_alias(&mut self, prefix: TypeId, name: &str) -> Option<TypeId> {
        self.refined_alias_in(prefix, name, false)
    }

    /// `lookup_refined`, through applied type aliases only if `applied`.
    fn refined_alias_in(&mut self, t: TypeId, name: &str, applied: bool) -> Option<TypeId> {
        let ty = *self.ty(t);
        match ty {
            Type::Refined(p, n, info) => match *self.ty(info) {
                Type::Alias(alias) if self.name(n) == name => Some(alias),
                _ => self.refined_alias_in(p, name, applied),
            },
            Type::Annotated(p, _) | Type::Skolem(_, p) => self.refined_alias_in(p, name, applied),
            Type::Rec(binder, p) => {
                let candidate = self.refined_alias_in(p, name, applied)?;
                let refers = self.any_part(candidate, &mut |u, x| *u.ty(x) == Type::RecThis(binder));
                (!refers).then_some(candidate)
            }
            Type::Applied(..) if !applied => None,
            Type::TypeRef(..) | Type::Sym(..) | Type::Applied(..) if self.dealias(t) != t => {
                let d = self.dealias(t);
                self.refined_alias_in(d, name, applied)
            }
            _ => None,
        }
    }

    /// `t` with its type members selected on `prefix`, a skolem, a refined or an applied type, replaced by
    /// the alias a refinement of `prefix` gives them (dotty's `derivedSelect`).
    pub fn refined_selects(&mut self, t: TypeId, prefix: TypeId) -> TypeId {
        if !matches!(
            self.ty(prefix),
            Type::Skolem(..) | Type::Refined(..) | Type::Rec(..) | Type::Applied(..)
        ) {
            return t;
        }
        self.map_type(t, &mut |u, x| {
            let name = match *u.ty(x) {
                Type::Sym(Some(p), s) if p == prefix && u.symbol(s).kind == Kind::Type => {
                    u.symbol(s).name.clone()
                }
                Type::TypeRef(p, name) if p == prefix => u.name(name).into(),
                _ => return None,
            };
            u.lookup_refined(prefix, &name)
        })
    }

    /// `t`, a type member a refinement of its prefix aliases replaced by the alias, repeatedly;
    /// a member only a refinement declares too.
    pub fn refinement_dealiased(&mut self, mut t: TypeId) -> TypeId {
        for _ in 0..MAX_STEPS {
            let info = match *self.ty(t) {
                Type::Sym(Some(pre), s) => self.refinement_info(pre, s),
                Type::TypeRef(pre, name) => self.refinement_named(pre, name),
                _ => break,
            };
            let Some(info) = info else { break };
            match *self.ty(info) {
                Type::Alias(alias) if alias != t => t = alias,
                _ => break,
            }
        }
        t
    }

    /// `t` with its references to type members that refinements of `refined` alias replaced by
    /// their aliases.
    pub fn with_refined_aliases(&mut self, t: TypeId, refined: TypeId) -> TypeId {
        if !matches!(self.ty(refined), Type::Refined(..)) {
            return t;
        }
        self.map_type(t, &mut |u, part| {
            let Type::Sym(Some(_), s) = *u.ty(part) else { return None };
            let info = u.refinement_info(refined, s)?;
            u.type_alias(info)
        })
    }
}
