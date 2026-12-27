// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The difference of two spaces (dotty's `minus`).

use super::space::{Covers, Prod, Space};
use super::{Exhaustivity, Res};
use crate::typer::Typer;

impl Exhaustivity {
    /// The values of `a` not in `b` (dotty's `minus`): a type space minus another by their
    /// parts, a case class's values minus its extractor pattern by their fields.
    pub fn minus(&mut self, t: &mut Typer<'_>, a: &Space, b: &Space) -> Res<Space> {
        self.step()?;
        Ok(match (a, b) {
            (Space::Empty, _) => Space::Empty,
            (_, Space::Empty) => a.clone(),
            (Space::Or(ss), _) => Space::Or(ss.iter().map(|s| self.minus(t, s, b)).collect::<Res<_>>()?),
            (_, Space::Or(ss)) => ss.iter().try_fold(a.clone(), |acc, s| self.minus(t, &acc, s))?,
            (&Space::Typ(tp1, _), &Space::Typ(tp2, _)) => {
                if self.is_sub(t, tp1, tp2)? {
                    Space::Empty
                } else if let Some(parts) = self.decompose(t, tp1)? {
                    self.minus(t, &Space::Or(parts), b)?
                } else if let Some(parts) = self.decompose(t, tp2)? {
                    self.minus(t, a, &Space::Or(parts))?
                } else {
                    a.clone()
                }
            }
            (&Space::Typ(tp1, _), Space::Prod(p)) => {
                if p.fun.covers != Covers::Partly && self.is_sub(t, tp1, p.tpe)? {
                    let expanded = Space::Prod(self.expand(t, tp1, tp1, p)?);
                    self.minus(t, &expanded, b)?
                } else if let Some(parts) = self.decompose(t, tp1)? {
                    self.minus(t, &Space::Or(parts), b)?
                } else {
                    a.clone()
                }
            }
            (Space::Prod(p), &Space::Typ(tp2, _)) => {
                if self.is_sub(t, p.tpe, tp2)? || self.simplify(t, a)? == Space::Empty {
                    Space::Empty
                } else if let Some(parts) = self.decompose(t, tp2)? {
                    self.minus(t, a, &Space::Or(parts))?
                } else {
                    a.clone()
                }
            }
            (Space::Prod(p1), Space::Prod(p2)) => self.minus_products(t, p1, p2)?,
        })
    }

    /// The values of extractor pattern `p1` not in `p2`: `(_, _) - (Some, None)` is
    /// `(None, _) | (_, Some)`.
    fn minus_products(&mut self, t: &mut Typer<'_>, p1: &Prod, p2: &Prod) -> Res<Space> {
        let whole = Space::Prod(p1.clone());
        if p1.fun != p2.fun || p1.args.len() != p2.args.len() {
            return Ok(whole);
        }
        let mut subs = Vec::new();
        for (x, y) in p1.args.iter().zip(&p2.args) {
            subs.push(self.minus(t, x, y)?);
        }
        for (x, sub) in p1.args.iter().zip(&subs) {
            if self.is_subspace(t, x, sub)? {
                return Ok(whole);
            }
        }
        if self.all(&subs, |e, s| e.is_subspace(t, s, &Space::Empty))? {
            return Ok(Space::Empty);
        }
        let mut spaces = Vec::new();
        for (i, sub) in subs.iter().enumerate() {
            for s in self.flatten(sub)? {
                let mut args = p1.args.clone();
                args[i] = s;
                spaces.push(Space::Prod(Prod { tpe: p1.tpe, fun: p1.fun, args }));
            }
        }
        Ok(Space::Or(spaces))
    }
}
