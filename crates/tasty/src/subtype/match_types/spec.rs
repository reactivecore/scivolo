// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The cases of a match type as SIP-56 patterns (dotty's `MatchTypeCaseSpec.analyze` and
//! `tryConvertToSpecPattern`).

use super::super::Cmp;
use super::super::refs::Meaning;
use super::type_members::Captures;
use crate::types::{Binder, NameId, Type, TypeId};
use crate::{Kind, SymbolId};

/// A legal pattern (dotty's `MatchTypeCasePattern`).
pub enum Pattern {
    /// A capture by index, and whether it is a wildcard.
    Capture(u32, bool),
    TypeTest,
    BaseTypeTest {
        class: SymbolId,
        args: Vec<Pattern>,
        needs_concrete: bool,
    },
    CompileTimeS(Box<Pattern>),
    /// An abstract or opaque type constructor, its reference and symbol, applied to argument
    /// patterns.
    AbstractTypeConstructor {
        tycon: TypeId,
        sym: SymbolId,
        args: Vec<Pattern>,
    },
    /// A type member refined as a capture, `C { type T = x }`: its name and capture pattern.
    TypeMemberExtractor {
        name: NameId,
        capture: Box<Pattern>,
    },
}

impl Pattern {
    fn needs_concrete_in_variant_pos(&self) -> bool {
        match self {
            Pattern::Capture(_, wildcard) => !wildcard,
            Pattern::TypeTest => false,
            _ => true,
        }
    }
}

/// A case of a match type.
pub enum Spec {
    /// A case without captures: its pattern and body.
    SubTypeTest(TypeId, TypeId),
    /// A case with captures and a legal pattern.
    Specced(Specced),
    /// A case with captures below Scala 3.4, matched by a subtype comparison.
    Legacy(Legacy),
    /// A case outside the patterns reduced here: an illegal pattern or missing captures.
    Unsupported,
}

pub struct Specced {
    pub binder: Binder,
    pub names: Vec<NameId>,
    /// The bounds of each capture.
    pub bounds: Vec<TypeId>,
    pub pattern: Pattern,
    pub pat: TypeId,
    pub body: TypeId,
}

/// A case with captures as written, its pattern and body over the captures of `binder`.
pub struct Legacy {
    pub binder: Binder,
    /// The name and bounds of each capture.
    pub params: Vec<(NameId, TypeId)>,
    pub pat: TypeId,
    pub body: TypeId,
}

impl Cmp<'_> {
    pub fn analyze(&mut self, case: TypeId) -> Spec {
        match *self.u.ty(case) {
            Type::MatchCase(pat, body) => Spec::SubTypeTest(pat, body),
            Type::Lambda { binder, params, result } => {
                let Type::MatchCase(pat, body) = *self.u.ty(result) else {
                    return Spec::Unsupported;
                };
                if self.u.match_type_rules == super::MatchTypeRules::Legacy {
                    let params = self.u.params_of(params).to_vec();
                    return Spec::Legacy(Legacy { binder, params, pat, body });
                }
                let names: Vec<_> = self.u.params_of(params).iter().map(|&(n, _)| n).collect();
                let bounds: Vec<TypeId> = self.u.params_of(params).iter().map(|&(_, b)| b).collect();
                let mut unaccounted = vec![true; names.len()];
                let pat = self.u.map_type(pat, &mut |u, x| Some(u.beta_reduced(x)).filter(|&r| r != x));
                if self.missing_captures(pat, binder, names.len()) {
                    return Spec::Unsupported;
                }
                let captures = Captures { binder, names: &names, bounds: &bounds };
                let Some(pattern) = self.spec_pattern(pat, 1, &captures, &mut unaccounted) else {
                    return Spec::Unsupported;
                };
                if unaccounted.contains(&true) {
                    return Spec::Unsupported;
                }
                Spec::Specced(Specced { binder, names, bounds, pattern, pat, body })
            }
            _ => Spec::Unsupported,
        }
    }

    /// Whether pattern `pat` misses one of the `n` captures of `binder`.
    fn missing_captures(&mut self, pat: TypeId, binder: Binder, n: usize) -> bool {
        let mut present = vec![false; n];
        self.u.map_type(pat, &mut |u, x| {
            if let Type::Param(b, i) = *u.ty(x)
                && b == binder
                && let Some(p) = present.get_mut(i as usize)
            {
                *p = true;
            }
            None
        });
        present.contains(&false)
    }

    /// `pat` as a legal pattern at `variance`; `None` for a pattern outside them.
    pub fn spec_pattern(
        &mut self,
        pat: TypeId,
        variance: i8,
        captures: &Captures,
        unaccounted: &mut [bool],
    ) -> Option<Pattern> {
        match *self.u.ty(pat) {
            Type::Param(b, i) if b == captures.binder => {
                *unaccounted.get_mut(i as usize)? = false;
                let name = self.u.name(*captures.names.get(i as usize)?);
                Some(Pattern::Capture(i, name == "_" || name.starts_with("_$")))
            }
            Type::Applied(tycon, args) if variance == 1 => {
                let args = self.u.types_of(args).to_vec();
                if matches!(self.u.ty(tycon), Type::Param(b, _) if *b == captures.binder) {
                    return None;
                }
                if !matches!(self.u.ty(tycon), Type::Sym(..) | Type::TypeRef(..)) {
                    return Some(Pattern::TypeTest);
                }
                let named = self.named(tycon)?;
                let s = named.sym?;
                if self.u.symbol(s).kind == Kind::Class {
                    if let Some(pairs) = self.nested_pairs(s, &args) {
                        return self.spec_pattern(pairs, variance, captures, unaccounted);
                    }
                    let variances = self.u.variances(s);
                    let pats = self.arg_patterns(&args, &variances, captures, unaccounted)?;
                    if pats.iter().all(|p| matches!(p, Pattern::TypeTest)) {
                        return Some(Pattern::TypeTest);
                    }
                    let needs_concrete = pats
                        .iter()
                        .zip(&variances)
                        .any(|(p, &v)| v != 0 && p.needs_concrete_in_variant_pos());
                    return Some(Pattern::BaseTypeTest { class: s, args: pats, needs_concrete });
                }
                if self.is_succ(tycon) && args.len() == 1 {
                    return match self.spec_pattern(args[0], variance, captures, unaccounted)? {
                        Pattern::TypeTest => Some(Pattern::TypeTest),
                        p => Some(Pattern::CompileTimeS(Box::new(p))),
                    };
                }
                if let Meaning::Abstract(..) = named.meaning {
                    let variances = self.u.variances(s);
                    let pats = self.arg_patterns(&args, &variances, captures, unaccounted)?;
                    if pats.iter().all(|p| matches!(p, Pattern::TypeTest)) {
                        return Some(Pattern::TypeTest);
                    }
                    return Some(Pattern::AbstractTypeConstructor { tycon, sym: s, args: pats });
                }
                if let Meaning::Alias(alias) = named.meaning
                    && let Some(l) = self.u.lambda(alias)
                    && l.params.len() == 1
                    && matches!(self.u.ty(l.result), Type::Refined(..))
                {
                    let applied = self.apply(alias, &args);
                    return self.spec_pattern(applied, variance, captures, unaccounted);
                }
                None
            }
            Type::Refined(parent, name, info) if variance == 1 => {
                self.refined_pattern((parent, name, info), captures, unaccounted)
            }
            _ => Some(Pattern::TypeTest),
        }
    }

    /// The patterns of type arguments `args` at `variances` (dotty's `recArgPatterns`).
    fn arg_patterns(
        &mut self,
        args: &[TypeId],
        variances: &[i8],
        captures: &Captures,
        unaccounted: &mut [bool],
    ) -> Option<Vec<Pattern>> {
        if variances.len() != args.len() {
            return None;
        }
        args.iter().zip(variances).map(|(&a, &v)| self.spec_pattern(a, v, captures, unaccounted)).collect()
    }
}
