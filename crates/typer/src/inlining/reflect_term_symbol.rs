// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! `TypeRepr.termSymbol` (dotty's `Type.termSymbol`).

use super::Reflect;
use crate::typer::Refusal;
use tasty::tags::OPAQUE;
use tasty::{Binder, Kind, NO_TYPE, ParamList, SymbolId, Type, TypeId};

/// One step of `termSymbol` through a type.
enum Step {
    /// The term the type refers to, or none.
    Found(Option<SymbolId>),
    /// The type a proxy stands for (dotty's `underlying`).
    Under(TypeId),
}

impl Reflect<'_> {
    /// `TypeRepr.termSymbol` (dotty's `Type.termSymbol`): the term or package a term reference names; for
    /// a proxy, the term symbol of the type it stands for: an alias's right-hand side, an abstract
    /// type's upper bound, an opaque type's right-hand side through the `this` of its owner and its
    /// upper bound elsewhere, a type lambda's result and the bound of its parameter, an applied
    /// type's constructor (unreduced, so none for `G[x.type]` with `type G[A] = A`), a match
    /// type's bound, the object of a module class's `this`, a class's self type, `T` of a Java
    /// member's `T?`. None for classes, constants, unions and intersections. Refuses references to
    /// parameters of lambdas it did not pass, and unresolved types.
    pub fn term_symbol(&mut self, mut t: TypeId) -> Result<Option<SymbolId>, Refusal> {
        let mut lambdas = Vec::new();
        for _ in 0..tasty::MAX_STEPS {
            if let Type::Lambda { binder, params, .. } = *self.u.ty(t) {
                lambdas.push((binder, params));
            }
            if let Some(bounds) = self.lambda_param_bounds(t, &lambdas) {
                t = bounds;
                continue;
            }
            match self.term_symbol_step(t)? {
                Step::Found(s) => return Ok(s),
                Step::Under(u) => t = u,
            }
        }
        Err(Refusal::gap("TypeRepr.termSymbol through more nested proxies than the step limit"))
    }

    /// The bounds of type lambda parameter `t` of one of `lambdas`, innermost first (dotty's
    /// `TypeParamRef.underlying`).
    fn lambda_param_bounds(&mut self, t: TypeId, lambdas: &[(Binder, ParamList)]) -> Option<TypeId> {
        let (binder, param) = match *self.u.ty(t) {
            Type::Param(b, i) => (b, Ok(i as usize)),
            Type::Local(b, n) => (b, Err(n)),
            _ => return None,
        };
        lambdas.iter().rev().find_map(|&(b, params)| {
            let params = self.u.params_of(params);
            let i = match param {
                Ok(i) if b == binder => i,
                Err(n) if b.0 == binder.0 => params.iter().position(|&(m, _)| m == n)?,
                _ => return None,
            };
            params.get(i).map(|&(_, bounds)| bounds)
        })
    }

    /// The answer of `termSymbol` for `t`, or the type it continues with.
    fn term_symbol_step(&mut self, t: TypeId) -> Result<Step, Refusal> {
        Ok(match *self.u.ty(t) {
            Type::Sym(_, s) if self.u.symbol(s).kind.is_term() => Step::Found(Some(s)),
            Type::TermRef(..) => Step::Found(self.u.resolve_ref(t)),
            Type::Package(p) => Step::Found(Some(p)),
            Type::Sym(prefix, s) => return self.type_ref_underlying(t, prefix, s),
            Type::TypeRef(prefix, _) => {
                let s =
                    self.u.resolve_ref(t).ok_or(Refusal::gap("TypeRepr.termSymbol of an unresolved type"))?;
                return self.type_ref_underlying(t, Some(prefix), s);
            }
            Type::This(c) => return self.this_underlying(c),
            Type::Applied(u, _)
            | Type::Lambda { result: u, .. }
            | Type::Match { bound: u, .. }
            | Type::Alias(u)
            | Type::Bounds(_, u)
            | Type::Wildcard(Some(u))
            | Type::Annotated(u, _)
            | Type::Refined(u, ..)
            | Type::Rec(_, u)
            | Type::ByName(u)
            | Type::Super(_, u)
            | Type::Skolem(_, u)
            | Type::Flexible(u) => Step::Under(u),
            Type::Constant(..)
            | Type::Str(_)
            | Type::And(..)
            | Type::Or(..)
            | Type::Method { .. }
            | Type::Poly { .. }
            | Type::MatchCase(..)
            | Type::NoPrefix
            | NO_TYPE
            | Type::Wildcard(None) => Step::Found(None),
            _ => {
                return Err(Refusal::gap(
                    "TypeRepr.termSymbol of a type parameter reference or an unresolved type",
                ));
            }
        })
    }

    /// What reference `t` to type symbol `s` through `prefix` stands for: none for a class, else
    /// its alias or bounds seen from `prefix` (dotty's `TypeRef.underlying`).
    fn type_ref_underlying(
        &mut self,
        t: TypeId,
        prefix: Option<TypeId>,
        s: SymbolId,
    ) -> Result<Step, Refusal> {
        let sym = self.u.symbol(s);
        if matches!(sym.kind, Kind::Class | Kind::Package) {
            return Ok(Step::Found(None));
        }
        if sym.flags.has(OPAQUE) {
            return self.opaque_underlying(t, prefix, s);
        }
        if let Some(alias) = self.u.referenced_alias(t) {
            return Ok(Step::Under(alias));
        }
        if self.u.alias_of(s).is_some() {
            return Err(Refusal::gap("TypeRepr.termSymbol of an alias not seen from its prefix"));
        }
        Ok(Step::Under(match prefix {
            Some(p) => self.u.member_info(p, s),
            None => self.u.info(s),
        }))
    }

    /// What reference `t` to opaque type `s` through `prefix` stands for: its right-hand side
    /// through the `this` of its owner, else its upper bound.
    fn opaque_underlying(&mut self, t: TypeId, prefix: Option<TypeId>, s: SymbolId) -> Result<Step, Refusal> {
        let this = prefix.and_then(|p| self.u.this_of(p)).and_then(|c| self.u.class_symbol(c));
        let seen = match this.is_some() && this == self.u.symbol(s).owner {
            true => self.u.opaque_rhs(s),
            false => self.u.opaque_upper(t).or_else(|| self.u.opaque_underlying(s, prefix)),
        };
        seen.map(Step::Under)
            .ok_or(Refusal::gap("TypeRepr.termSymbol of an opaque type without a known bound"))
    }

    /// What `C.this` stands for: the object of module class `C`, else `C`'s self type.
    fn this_underlying(&mut self, c: TypeId) -> Result<Step, Refusal> {
        let class =
            self.u.class_symbol(c).ok_or(Refusal::gap("TypeRepr.termSymbol of an unresolved this"))?;
        if self.u.is_module_class(class) {
            let module = self.u.source_module(class);
            return module
                .map(|m| Step::Found(Some(m)))
                .ok_or(Refusal::gap("TypeRepr.termSymbol of an object's this"));
        }
        Ok(Step::Under(self.u.self_type(class)))
    }
}
