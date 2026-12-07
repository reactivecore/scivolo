// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The local values `quotes.reflect` refers to and defines: `Ident.apply`, `ValDef.let`.

use super::Reflect;
use crate::tpd::TNodeId;
use crate::typer::Refusal;
use tasty::tags::SYNTHETIC;
use tasty::{Kind, SymbolId};

impl Reflect<'_> {
    /// An identifier of local value `s`.
    pub fn local_ident(&mut self, s: SymbolId) -> Result<TNodeId, Refusal> {
        let span = self.span;
        Ok(self.build()?.static_ident(s, span))
    }

    /// The definition of a synthetic value `name` of `owner` with right-hand side `rhs` and the
    /// TASTy modifier bits `flags` (dotty's `SyntheticValDef`), and a reference to it.
    pub fn let_(
        &mut self,
        owner: SymbolId,
        name: &str,
        rhs: TNodeId,
        flags: u64,
    ) -> Result<(TNodeId, TNodeId), Refusal> {
        let info = self.tpd.get(rhs).tpe.ok_or(Refusal::gap("ValDef.let of a term without a type"))?;
        let info = self.u.widen(info);
        let s = self.new_term((owner, name, Kind::Val), info, flags | 1u64 << SYNTHETIC)?;
        let vdef = self.unpositioned_val_def(s, Some(rhs))?;
        let vdef = self.positioned(vdef);
        let span = self.span;
        Ok((vdef, self.build()?.static_ident(s, span)))
    }
}
