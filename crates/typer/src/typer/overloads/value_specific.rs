// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! The most specific among methods and the `apply` methods of a value of the same name.

use super::applicability::{ArgMatch, applicable, param_types};
use super::specific::compare_owner;
use super::{AMBIGUOUS, Member, Unchosen, VALUE_APPLY};
use crate::ctx::Ctx;
use crate::typer::{Refusal, Typer};
use std::cmp::Ordering;
use tasty::{SymbolId, TypeId};

/// Makes the error of the equally specific alternatives `tied`, an `apply` member of `vt` shown as
/// the value `value`.
pub fn ambiguity(tied: &[Member], (value, vt): (SymbolId, TypeId)) -> Unchosen {
    let mut alts: Vec<SymbolId> =
        tied.iter().map(|&(alt, pre)| if pre == Some(vt) { value } else { alt }).collect();
    alts.dedup();
    Unchosen { what: AMBIGUOUS, ambiguous: Some(alts) }
}

/// Finds the alternative of `fitting` preferred over each other one.
pub fn most_specific(t: &mut Typer, fitting: &[Member], ctx: Ctx) -> Result<Option<Member>, Refusal> {
    let mut best = None;
    for &a in fitting {
        let mut beats_all = true;
        for &b in fitting.iter().filter(|&&b| b != a) {
            beats_all &= compare(t, a, b, ctx)? == Ordering::Greater;
        }
        if beats_all {
            best = Some(a);
        }
    }
    Ok(best)
}

/// Compares methods `a` and `b` by their owners, a subclass or an object whose companion class
/// is one winning, and by their parameter types (dotty's `compareWithTypes`).
fn compare(t: &mut Typer, a: Member, b: Member, ctx: Ctx) -> Result<Ordering, Refusal> {
    let owner = compare_owner(t, a.0, b.0);
    let (wins_a, wins_b) = (as_good(t, a, b, ctx)?, as_good(t, b, a, ctx)?);
    Ok(match owner {
        Ordering::Greater if wins_a || !wins_b => Ordering::Greater,
        Ordering::Less if wins_b || !wins_a => Ordering::Less,
        Ordering::Equal => wins_a.cmp(&wins_b),
        _ => Ordering::Equal,
    })
}

/// Checks whether method `a` is as good as `b` (dotty's `isAsGood` of methods): `b` takes the
/// parameter types of `a`.
fn as_good(t: &mut Typer, (a, pa): Member, (b, pb): Member, ctx: Ctx) -> Result<bool, Refusal> {
    let Some((formals, false)) = param_types(t, a, pa, false) else { return Err(VALUE_APPLY) };
    applicable(t, b, pb, &formals, false, ArgMatch::Compatible, ctx).ok_or(VALUE_APPLY)
}
