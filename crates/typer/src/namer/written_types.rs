// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! The types written for values, methods and parameters, whose classes are completed after them.

use crate::ctx::{Ctx, Mode};
use crate::typer::Typer;
use syntax::ast::NodeId;
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// Completes the classes without type parameters that the info of value or method `sym`, set
    /// now, names, as `C` of `val v: C` for `class C extends P[X.v.type]` in `object X`.
    pub fn complete_named_classes(&mut self, sym: SymbolId) {
        let info = self.u.info(sym);
        let mut named = Vec::new();
        self.u.map_type(info, &mut |u, part| {
            named.extend(u.sym_of(part));
            None
        });
        for s in named {
            if self.is_pending_plain_class(s) && self.u.is_class(s) {
                self.complete(s);
            }
        }
    }

    /// The type of value type tree `tpt`, typed ahead in `ctx`; the classes it names that are not
    /// completed yet stay so (`complete_named_classes`).
    pub fn value_type_ahead(&mut self, tpt: NodeId, ctx: Ctx) -> TypeId {
        let ctx = ctx.with_mode(ctx.mode.with(Mode::PENDING_CLASSES));
        let typed = self.typed_type(tpt, ctx);
        self.typed_ahead(tpt, typed, ctx);
        let tpe = self.tpd.tpe(typed);
        self.check_simple_kinded(tpe, tpt);
        tpe
    }
}
