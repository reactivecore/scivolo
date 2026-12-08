// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! References by full name that desugaring makes to library symbols.

use super::Typer;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, TName};
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Types a reference desugaring made to the library symbol of full name `sym`: a type tree for a
    /// type (dotty's `TypeTree(sym.typeRef)`), else an identifier of its simple name (`ref(sym)`).
    pub fn typed_full_ref(&mut self, id: NodeId, sym: TName, ctx: Ctx) -> TNodeId {
        let full = self.text(sym.name).to_owned();
        let span = self.ast.span(id);
        if sym.is_type {
            let Some(tpe) = self.full_type(&full, ctx) else {
                return self.unsupported_text(id, format!("reference to {full}"));
            };
            return self.type_tree(tpe, span, false);
        }
        let Some(s) = self.resolve_full_name(&full, false) else {
            return self.unsupported_text(id, format!("reference to {full}"));
        };
        self.build().static_ident(s, span)
    }

    /// The symbol of full name `full`, e.g. `scala.Predef$.classOf`, a type if `is_type`.
    pub fn resolve_full_name(&mut self, full: &str, is_type: bool) -> Option<SymbolId> {
        let (outer, last) = full.rsplit_once('.').unwrap_or(("", full));
        let mut owner = self.u.root();
        for seg in outer.split('.').filter(|s| !s.is_empty()) {
            let decls = self.u.decl(owner, seg).ok()?;
            owner =
                decls.into_iter().find(|&d| matches!(self.u.symbol(d).kind, Kind::Package | Kind::Class))?;
        }
        let decls = match self.u.symbol(owner).kind {
            Kind::Class => self.class_members(owner, last),
            _ => self.u.decl(owner, last).ok()?,
        };
        let mut found = decls.into_iter().filter(|&d| self.u.is_type_symbol(d) == is_type);
        let s = found.next()?;
        found.next().is_none().then_some(s)
    }
}
