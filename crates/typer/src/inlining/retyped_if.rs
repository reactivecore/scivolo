// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//! The `if`s of an inline body, reduced where the condition is constant (dotty's
//! `InlineTyper.typedIf`).

use super::{Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::Refusal;
use rustc_hash::FxHashMap;
use syntax::ast::constant::Constant as C;
use tasty::{SymbolId, Type};

/// The error of an `inline if` whose condition is not constant, before the condition shown.
const NOT_CONSTANT: &str = "Cannot reduce `inline if` because its condition is not a constant value: ";
/// The refusal of such an `inline if` whose condition the error cannot show.
const UNSHOWN_CONDITION: Refusal = Refusal::dotty_error("inline if whose condition is not a constant value");

impl Inlining<'_> {
    /// Retypes `t` if it is an `if`: the branch a constant condition selects, or the `if` with
    /// both branches retyped; an `inline if` on another condition is an error, refused for a
    /// condition the message cannot show.
    pub fn retype_if(
        &mut self,
        t: TNodeId,
        args: &FxHashMap<SymbolId, TNodeId>,
        owner: SymbolId,
    ) -> Result<TNodeId, Unsupported> {
        let T::If { cond, thenp, elsep, inline } = *self.tpd.tree(t) else { return Ok(t) };
        let span = self.tpd.span(t);
        let cond = self.retype_forced(inline, cond, args, owner)?;
        if let Some(C::Boolean(b)) = self.constant_of(cond) {
            let selected = self.retype(if b { thenp } else { elsep }, args, owner)?;
            if self.pure().is_idempotent_expr(cond) {
                return Ok(selected);
            }
            let span = self.envelope(&[cond], selected);
            return self.block(&[cond], selected, span);
        }

        if inline {
            let shown = self.code(cond, false).ok_or((span, UNSHOWN_CONDITION))?;
            self.note_error_source(span);
            self.report_inlined(span, format!("{NOT_CONSTANT}{shown}").into());
            self.tpd.get_mut(t).tpe = Some(self.u.intern_type(Type::Error));
            return Ok(t);
        }

        let (thenp, elsep) = (self.retype(thenp, args, owner)?, self.retype(elsep, args, owner)?);
        let tpe = self.u.lub(self.tpd.tpe(thenp), self.tpd.tpe(elsep));
        let made = self.tpd.node(T::If { cond, thenp, elsep, inline }, span, Some(tpe), None);
        if self.in_macro_result {
            self.check_macro_node(made)?;
        }
        Ok(made)
    }
}
