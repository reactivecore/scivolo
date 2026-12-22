// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! Spaces of values and their difference (dotty's `Space`, `simplify`, `isSubspace`, `minus`).

use super::{Exhaustivity, Res, Unsupported};
use crate::typer::Typer;
use tasty::{SymbolId, Type, TypeId};

/// A set of values (dotty's `Space`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Space {
    Empty,
    /// The values of a type; `true` if a decomposition made it, which counterexamples show.
    Typ(TypeId, bool),
    /// The values an extractor pattern matches.
    Prod(Prod),
    Or(Vec<Space>),
}

/// The values extractor pattern `fun(args)` matches (dotty's `Prod`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Prod {
    /// The type of the values the pattern matches.
    pub tpe: TypeId,
    pub fun: Extractor,
    pub args: Vec<Space>,
}

/// The `unapply` method of an extractor pattern.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Extractor {
    pub sym: SymbolId,
    /// The synthetic `unapply` of a case class, which matches every value of its class.
    pub irrefutable: bool,
}

impl Exhaustivity {
    /// Simplifies `s` so that a space without values becomes `Empty` (dotty's `simplify`): a
    /// product with an empty argument or of a type without parts, a union of empty spaces, a
    /// sealed type all of whose children are left out, and a case class with a field without
    /// values (dotty's `expandCaseClass`), as `S(witness: Eq[Int, String])`.
    pub fn simplify(&mut self, t: &mut Typer<'_>, s: &Space) -> Res<Space> {
        self.step()?;
        Ok(match s {
            Space::Prod(p) => {
                let args = p.args.iter().map(|a| self.simplify(t, a)).collect::<Res<Vec<_>>>()?;
                if args.contains(&Space::Empty) || self.is_uninhabited(t, p.tpe)? {
                    Space::Empty
                } else {
                    Space::Prod(Prod { tpe: p.tpe, fun: p.fun, args })
                }
            }
            Space::Or(ss) => {
                let mut out = Vec::new();
                for s in ss {
                    let s = self.simplify(t, s)?;
                    if s != Space::Empty {
                        out.push(s);
                    }
                }
                match out.len() {
                    0 => Space::Empty,
                    1 => out.pop().expect("one space"),
                    _ => Space::Or(out),
                }
            }
            Space::Typ(tp, _) if self.is_uninhabited(t, *tp)? || self.has_empty_field(t, *tp)? => {
                Space::Empty
            }
            s => s.clone(),
        })
    }

    /// Whether every value of space `a` is in space `b` (dotty's `isSubspace`): a type by
    /// subtyping or by its parts (`Option[Int]` by `Some[Int]` and `None`), the parts of `b` unless
    /// it is a type parameter or an abstract type; the values of a case class in its extractor
    /// pattern by its fields (`Some[S]` in `Some(_)`); an extractor pattern in another of the same
    /// `unapply` by its arguments. Refuses what `decompose` refuses.
    pub fn is_subspace(&mut self, t: &mut Typer<'_>, a: &Space, b: &Space) -> Res<bool> {
        let (a, b) = (self.simplify(t, a)?, self.simplify(t, b)?);
        Ok(match (&a, &b) {
            (Space::Empty, _) => true,
            (_, Space::Empty) => false,
            (Space::Or(ss), _) => self.all(ss, |e, s| e.is_subspace(t, s, &b))?,
            (Space::Typ(..), Space::Or(ss)) => {
                self.any(ss, |e, s| e.is_subspace(t, &a, s))? || self.decomposed_subspace(t, &a, &b)?
            }
            (_, Space::Or(_)) => {
                let rest = self.minus(t, &a, &b)?;
                self.simplify(t, &rest)? == Space::Empty
            }
            (&Space::Typ(tp1, _), &Space::Typ(tp2, _)) => {
                if is_sub(t, tp1, tp2)? || self.decomposed_subspace(t, &a, &b)? {
                    return Ok(true);
                }
                match self.decompose(t, tp2)? {
                    Some(parts) if !is_abstract_ref(t, tp2) => self.is_subspace(t, &a, &Space::Or(parts))?,
                    _ => false,
                }
            }
            (Space::Prod(p), &Space::Typ(tp2, _)) => is_sub(t, p.tpe, tp2)?,
            (&Space::Typ(tp1, _), Space::Prod(p)) => {
                if is_sub(t, tp1, p.tpe)? && p.fun.irrefutable {
                    let expanded = Space::Prod(self.expand(t, p.tpe, tp1, p)?);
                    if self.is_subspace(t, &expanded, &b)? {
                        return Ok(true);
                    }
                }
                self.decomposed_subspace(t, &a, &b)?
            }
            (Space::Prod(p1), Space::Prod(p2)) => {
                p1.fun == p2.fun
                    && p1.args.len() == p2.args.len()
                    && (0..p1.args.len())
                        .try_fold(true, |ok, i| Ok(ok && self.is_subspace(t, &p1.args[i], &p2.args[i])?))?
            }
        })
    }

    /// Splits space `s` into spaces without unions, for counterexamples (dotty's `flatten`): a
    /// union into its operands, an extractor pattern into one per combination of its arguments'
    /// parts, as `Some(A | B)` into `Some(A)` and `Some(B)`. Refuses past the step budget.
    pub fn flatten(&mut self, s: &Space) -> Res<Vec<Space>> {
        self.step()?;
        Ok(match s {
            Space::Or(ss) => {
                let mut out = Vec::new();
                for s in ss {
                    out.extend(self.flatten(s)?);
                }
                out
            }
            Space::Prod(p) => {
                let mut combos: Vec<Vec<Space>> = vec![Vec::new()];
                for a in &p.args {
                    let flat = self.flatten(a)?;
                    let mut next = Vec::new();
                    for c in &combos {
                        for f in &flat {
                            self.step()?;
                            let mut c = c.clone();
                            c.push(f.clone());
                            next.push(c);
                        }
                    }
                    combos = next;
                }
                combos.into_iter().map(|args| Space::Prod(Prod { tpe: p.tpe, fun: p.fun, args })).collect()
            }
            s => vec![s.clone()],
        })
    }

    /// Whether type space `a` decomposes into parts that are a subspace of `b`.
    fn decomposed_subspace(&mut self, t: &mut Typer<'_>, a: &Space, b: &Space) -> Res<bool> {
        let &Space::Typ(tp, _) = a else { return Ok(false) };
        match self.decompose(t, tp)? {
            Some(parts) => self.is_subspace(t, &Space::Or(parts), b),
            None => Ok(false),
        }
    }

    /// Whether `f` holds for each of `ss`.
    pub fn all(&mut self, ss: &[Space], mut f: impl FnMut(&mut Self, &Space) -> Res<bool>) -> Res<bool> {
        for s in ss {
            if !f(self, s)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether `f` holds for one of `ss`.
    fn any(&mut self, ss: &[Space], mut f: impl FnMut(&mut Self, &Space) -> Res<bool>) -> Res<bool> {
        for s in ss {
            if f(self, s)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Whether `a <: b` (dotty's `isSubType`). Refuses when the class of `a` derives from class type
/// `b` but `a` is not found below `b`, as `HK[F]` of `case class HK[F[_]](f: F[Int])` and its
/// pattern `HK(_)`.
pub fn is_sub(t: &mut Typer<'_>, a: TypeId, b: TypeId) -> Res<bool> {
    if t.u.is_subtype(a, b) {
        return Ok(true);
    }
    if t.is_term_ref(b) || matches!(t.u.ty(b), Type::Constant(..) | Type::Str(_)) {
        return Ok(false);
    }
    match (t.u.class_symbol(a), t.u.class_symbol(b)) {
        (Some(ca), Some(cb)) if t.u.derives_from(ca, cb) => Err(Unsupported),
        _ => Ok(false),
    }
}

/// Whether `tp` is a type parameter or an abstract type member, which a pattern's type does
/// not decompose (dotty's `rhsDecompositionAllowed`).
fn is_abstract_ref(t: &mut Typer<'_>, tp: TypeId) -> bool {
    let tp = t.u.dealias(tp);
    match t.u.sym_ref(tp) {
        Some((_, s)) => matches!(t.u.symbol(s).kind, tasty::Kind::TypeParam | tasty::Kind::Type),
        None => matches!(t.u.ty(tp), tasty::Type::Param(..)),
    }
}
