// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//! `Conversion.into[T]` in the types of parameters: `T @$into` in the parameter's own type,
//! `into[T]` again in its method's type (dotty's `suppressInto` and `revealInto`).

use crate::typer::Typer;
use tasty::{SymbolId, Type, TypeId};

/// Limits the aliases one `suppress_into` or `reveal_into` expands, so that cyclic aliases
/// (`type T = Option[T]` through objects) stay unexpanded for the cycle check to report.
pub const MAX_ALIAS_EXPANSIONS: u32 = 256;

impl Typer<'_> {
    /// `t` with its covariant occurrences of `into[T]` as `T @$into`.
    pub fn suppress_into(&mut self, t: TypeId) -> TypeId {
        let Some((into, silent)) = self.conversion_into() else { return t };
        let mut budget = MAX_ALIAS_EXPANSIONS;
        self.map_into(t, 1, &mut budget, &mut |u, t| match u.applied(t).map(|(c, a)| (c, a.to_vec())) {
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
        self.map_into(t, 1, &mut budget, &mut |u, t| match u.annotated(t) {
            Some((arg, a)) if u.class_symbol(a) == Some(silent) => Some(u.intern_applied(tycon, &[arg])),
            _ => None,
        })
    }

    /// `scala.Conversion.into` and `scala.annotation.internal.$into`.
    fn conversion_into(&mut self) -> Option<(SymbolId, SymbolId)> {
        let into = self.resolve_full_name("scala.Conversion$.into", true)?;
        Some((into, self.resolve_full_name("scala.annotation.internal.$into", true)?))
    }

    /// `t` with `f` applied to its parts of non-negative variance, `t`'s being `v`; a non-opaque
    /// alias is replaced by its mapped right-hand side if that changes (dotty's
    /// `FollowAliasesMap`), while `budget` aliases remain to expand.
    fn map_into(
        &mut self,
        t: TypeId,
        v: i8,
        budget: &mut u32,
        f: &mut impl FnMut(&mut tasty::Universe, TypeId) -> Option<TypeId>,
    ) -> TypeId {
        if v < 0 {
            return t;
        }
        if let Some(mapped) = f(self.u, t) {
            return mapped;
        }
        let dealiased = if *budget > 0 { self.dealias_keep_annots(t) } else { t };
        if dealiased != t {
            *budget -= 1;
            let mapped = self.map_into(dealiased, v, budget, f);
            return if mapped != dealiased { mapped } else { t };
        }
        match *self.u.ty(t) {
            Type::Or(a, b, soft) => {
                let (a, b) = (self.map_into(a, v, budget, f), self.map_into(b, v, budget, f));
                self.u.intern_type(Type::Or(a, b, soft))
            }
            Type::And(a, b) => {
                let (a, b) = (self.map_into(a, v, budget, f), self.map_into(b, v, budget, f));
                self.u.intern_type(Type::And(a, b))
            }
            Type::ByName(r) => {
                let r = self.map_into(r, v, budget, f);
                self.u.intern_type(Type::ByName(r))
            }
            Type::Annotated(r, a) => {
                let r = self.map_into(r, v, budget, f);
                self.u.intern_type(Type::Annotated(r, a))
            }
            Type::Applied(c, args) => {
                let variances = self.variance_ops().tycon_variances(c);
                let args: Vec<_> = (0..self.u.types_of(args).len())
                    .map(|i| {
                        let a = self.u.types_of(args)[i];
                        self.map_into(a, v * variances.get(i).copied().unwrap_or(0), budget, f)
                    })
                    .collect();
                self.u.intern_applied(c, &args)
            }
            _ => t,
        }
    }

    /// `t` with its non-opaque aliases followed, keeping annotations (dotty's
    /// `dealiasKeepAnnotsAndOpaques`).
    fn dealias_keep_annots(&mut self, mut t: TypeId) -> TypeId {
        for _ in 0..tasty::MAX_STEPS {
            if self.u.annotated(t).is_some() {
                return t;
            }
            match self.u.dealias_step(t) {
                next if next == t => return t,
                next => t = next,
            }
        }
        t
    }
}
