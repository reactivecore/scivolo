// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Why a macro's implicit search failed.

use super::super::Typer;
use tasty::{SymbolId, TypeId};

/// Explains the failure of the last implicit search, of type `pt`, as a macro reads it with
/// `ImplicitSearchFailure.explanation` (dotty's `SearchFailureType.explanation`): names the two
/// candidates if it was `ambiguous`, only the type for candidates dotty shows alike or an
/// ambiguous argument of a candidate, two local ones latest first as dotty finds them; else that nothing was found, for `pt` also where dotty names
/// the type of a candidate's argument.
pub fn search_explanation(t: &mut Typer<'_>, pt: TypeId, ambiguous: bool) -> String {
    let shown = t.message_text(pt).unwrap_or_else(|| t.u.show_user(pt));
    if !ambiguous {
        return format!("no implicit values were found that match type {shown}");
    }

    let pair = t.history.ambiguity.take().and_then(|(a, b)| {
        let local = |s: SymbolId| t.u.symbol(s).owner.is_some_and(|o| t.u.symbol(o).kind.is_term());
        let (a, b) = if local(a.sym) && local(b.sym) { (b.sym, a.sym) } else { (a.sym, b.sym) };
        Some((located(t, a)?, located(t, b)?))
    });
    match pair {
        Some((a, b)) if a != b => format!("both {a} and {b} match type {shown}"),
        _ => format!("several implicit values match type {shown} or an argument of one that does"),
    }
}

/// Shows `sym` as dotty's `showLocated` does: `object Short in object Ordering`, `parameter c` for
/// a local one; `None` if its owner is shown otherwise.
pub fn located(t: &mut Typer<'_>, sym: SymbolId) -> Option<String> {
    let s = t.u.symbol(sym);
    let (name, owner) = (s.name.clone(), s.owner?);
    let shown = match t.u.is_module(sym) {
        true => format!("object {name}"),
        false => t.syms.described(t.u, sym),
    };
    Some(format!("{shown}{}", t.location(owner)?))
}
