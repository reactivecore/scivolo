//! Erased definitions in inline code: `scala.compiletime.erasedValue` and the definitions
//! flagged `erased` (dotty's `isErased`).

use super::Inlining;
use crate::tpd::{TNodeId, Tpd};
use tasty::tags::ERASED;
use tasty::{SymbolId, Type, Universe};

/// Whether `sym` is `erasedValue` of `scala.compiletime` or `scala.caps`.
pub fn is_erased_value(u: &Universe, sym: SymbolId) -> bool {
    matches!(u.symbol(sym).name.as_str(), "erasedValue" | "unsafeErasedValue")
        && (u.full_name_starts_with(sym, "scala.compiletime.") || u.full_name_starts_with(sym, "scala.caps."))
}

/// Determines whether `t`, a type application of `fun`, is pure as an erased value:
/// `compiletime.erasedValue` of a constant type, or an erased value of `scala.caps` (dotty's
/// `exprPurity` of a `TypeApply`).
pub fn is_pure_erased_value(u: &mut Universe, tpd: &Tpd, t: TNodeId, fun: TNodeId) -> bool {
    let Some(s) = tpd.sym(fun).filter(|&s| is_erased_value(u, s)) else { return false };
    if u.full_name_starts_with(s, "scala.caps.") {
        return true;
    }
    let Some(tpe) = tpd.get(t).tpe else { return false };
    let tpe = u.dealias(tpe);
    matches!(u.ty(tpe), Type::Constant(..) | Type::Str(_))
}

impl Inlining<'_> {
    pub fn is_erased(&self, sym: SymbolId) -> bool {
        self.u.symbol(sym).flags.has(ERASED) || is_erased_value(self.u, sym)
    }
}
