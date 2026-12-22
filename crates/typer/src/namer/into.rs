// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//! `Conversion.into[T]` in the types of parameters: `T @$into` in the parameter's own type,
//! `into[T]` again in its method's type (dotty's `suppressInto` and `revealInto`).

use crate::typer::Typer;
use tasty::approx::{self, Approx};
use tasty::{SymbolId, Type, TypeId, Universe};

/// Limits the aliases one `suppress_into` or `reveal_into` expands, so that cyclic aliases
/// (`type T = Option[T]` through objects) stay unexpanded for the cycle check to report.
pub const MAX_ALIAS_EXPANSIONS: u32 = 256;

impl Typer<'_> {
    /// `t` with its covariant occurrences of `into[T]` as `T @$into`.
    pub fn suppress_into(&mut self, t: TypeId) -> TypeId {
        let Some((into, silent)) = self.conversion_into() else { return t };
        let mut budget = MAX_ALIAS_EXPANSIONS;
        map_into(self.u, t, 1, &mut budget, &mut |u, t| match u.applied(t).map(|(c, a)| (c, a.to_vec())) {
            Some((c, args)) if args.len() == 1 && u.referenced(c) == Some(into) => {
                let annot = crate::defn::type_ref(u, silent);
                Some(u.intern_type(Type::Annotated(args[0], annot)))
            }
            _ => None,
        })
    }

    /// `t` with its covariant occurrences of `T @$into` as `into[T]`.
    pub fn reveal_into(&mut self, t: TypeId) -> TypeId {
        let Some((into, silent)) = self.conversion_into() else { return t };
        let Some(module) = self.resolve_full_name("scala.Conversion", false) else { return t };
        let module = crate::defn::type_ref(self.u, module);
        let tycon = self.u.intern_type(Type::Sym(Some(module), into));
        let mut budget = MAX_ALIAS_EXPANSIONS;
        map_into(self.u, t, 1, &mut budget, &mut |u, t| match u.annotated(t) {
            Some((arg, a)) if u.class_symbol(a) == Some(silent) => Some(u.intern_applied(tycon, &[arg])),
            _ => None,
        })
    }

    /// Finds `scala.Conversion.into` and `scala.annotation.internal.$into`.
    pub fn conversion_into(&mut self) -> Option<(SymbolId, SymbolId)> {
        let into = self.resolve_full_name("scala.Conversion$.into", true)?;
        Some((into, self.resolve_full_name("scala.annotation.internal.$into", true)?))
    }
}

/// Maps `t`, at variance `v`, by applying `f` to its parts of non-negative variance; a match type
/// is kept, a non-opaque alias replaced by its mapped right-hand side if that changes (dotty's
/// `FollowAliasesMap`), while `budget` aliases remain to expand.
fn map_into(
    u: &mut Universe,
    t: TypeId,
    v: i8,
    budget: &mut u32,
    f: &mut dyn FnMut(&mut Universe, TypeId) -> Option<TypeId>,
) -> TypeId {
    if v >= 0
        && let Some(mapped) = f(u, t)
    {
        return mapped;
    }
    if matches!(u.ty(t), Type::Match { .. }) {
        return t;
    }
    let dealiased = if *budget > 0 { dealias_keep_annots(u, t) } else { t };
    if dealiased != t {
        *budget -= 1;
        let mapped = map_into(u, dealiased, v, budget, f);
        return if mapped != dealiased { mapped } else { t };
    }
    approx::map_over(u, t, v, &mut |u, part, v| Approx::Exact(map_into(u, part, v, budget, f))).hi()
}

/// `t` with its non-opaque aliases followed, keeping annotations (dotty's
/// `dealiasKeepAnnotsAndOpaques`).
fn dealias_keep_annots(u: &mut Universe, mut t: TypeId) -> TypeId {
    for _ in 0..tasty::MAX_STEPS {
        if u.annotated(t).is_some() {
            return t;
        }
        match u.dealias_step(t) {
            next if next == t => return t,
            next => t = next,
        }
    }
    t
}
