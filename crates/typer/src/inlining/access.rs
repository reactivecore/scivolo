// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala

use super::{Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T};
use tasty::{SymbolId, Type};

impl Inlining<'_> {
    /// Reports retyped selection or `new` `t`, owned by `owner`, if what it refers to is not
    /// accessible where the outermost call is: a member selected through its qualifier, the class
    /// `new` creates through its prefix (dotty's `InlineTyper.typedSelect` and `typedNew` through
    /// `ensureAccessible`). Leaves out a selected inline method, which expands, a class `new`
    /// applies to type arguments, which `ensureAccessible` does not check, and code without the
    /// call's context; refused where the message is not known.
    pub fn check_access(&mut self, t: TNodeId, owner: SymbolId) -> Result<(), Unsupported> {
        let Some(ctx) = self.ctx else { return Ok(()) };
        let (sym, prefix, span) = match *self.tpd.tree(t) {
            T::Select { qualifier, .. } => {
                let sym = self.tpd.sym(t).filter(|&s| !self.is_inline_method(s));
                (sym, self.tpd.get(qualifier).tpe, self.tpd.span(t))
            }
            T::New { tpt } => {
                let Some(tpe) = self.tpd.get(tpt).tpe else { return Ok(()) };
                let prefix = match *self.u.ty(tpe) {
                    Type::Sym(Some(prefix), _) | Type::TypeRef(prefix, _) => prefix,
                    _ => return Ok(()),
                };
                (self.u.referenced(tpe), Some(prefix), self.tpd.span(tpt))
            }
            _ => return Ok(()),
        };
        let (Some(sym), Some(prefix)) = (sym, prefix) else { return Ok(()) };

        let at = if self.depth == 0 { span } else { self.outermost_span };
        let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
        let reported = self.host.error_count().0;
        let checked = self.host.check_access(lent, (sym, prefix), ctx.with_owner(owner), (at, span));
        if self.host.error_count().0 > reported {
            self.count_speculative_error();
        }
        checked.map_err(|what| (span, what).into())
    }
}
