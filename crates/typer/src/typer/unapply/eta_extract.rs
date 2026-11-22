// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala

use super::super::Typer;
use super::fun::view_may_supply;
use crate::ctx::Ctx;
use crate::defn;
use names::nme;
use syntax::ast::Span;
use tasty::{SymbolId, TypeId};

/// Whether the eta-expansion of method `s` at `span`, as `(c: Int) => Literal(c)` of
/// `def Literal(c: Int)(using Context)`, may have a member `unapply` or `unapplySeq` through an
/// extension method or an implicit view; also if its function type is not known.
pub fn eta_may_extract(t: &mut Typer<'_>, s: SymbolId, span: Span, ctx: Ctx) -> bool {
    let info = t.u.info(s);
    let info = t.u.poly(info).map_or(info, |p| p.result);
    let Some(m) = t.u.method(info).filter(|m| !m.implicit) else { return true };
    let mut parts: Vec<TypeId> = m.params.iter().map(|&(_, p)| p).collect();
    let mut result = m.result;
    while let Some(r) = t.u.method(result) {
        if !r.implicit {
            return true;
        }
        result = r.result;
    }
    parts.push(result);

    let Some(class) = t.resolve_full_name(&format!("scala.Function{}", parts.len() - 1), true) else {
        return true;
    };
    let site = defn::type_ref(t.u, class);
    let site = t.u.intern_applied(site, &parts);
    let eta = t.build().ident(s, site, span);
    [nme::UNAPPLY, nme::UNAPPLY_SEQ]
        .into_iter()
        .any(|name| t.extension_visible(name, ctx) || view_may_supply(t, eta, name, ctx))
}
