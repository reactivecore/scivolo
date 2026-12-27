//! Trees of stable paths.

use crate::Lower;
use syntax::ast::Span;
use tasty::{Type, TypeId};
use typer::tpd::TNodeId;

/// Builds the tree of path `t` at `span` (dotty's `tpd.ref` of a `TermRef`): `C.this`, a local or
/// static term, or a member selected on such a path, `b.x` or `C.this.f.x`. `None` for other types.
pub fn path_tree(l: &mut Lower, t: TypeId, span: Span) -> Option<TNodeId> {
    let (prefix, s) = match *l.u.ty(t) {
        Type::This(c) => {
            let class = l.u.class_symbol(c)?;
            return Some(l.this(class, span));
        }
        Type::Sym(prefix, s) => (prefix, s),
        Type::TermRef(prefix, _) => (Some(prefix), l.u.resolve_ref(t)?),
        _ => return None,
    };
    if !l.u.symbol(s).kind.is_term() {
        return None;
    }
    match prefix.filter(|&p| !is_package_prefix(l, p)) {
        Some(p) if !l.u.is_local(s) => {
            let qual = path_tree(l, p, span)?;
            Some(l.select(qual, s, span))
        }
        _ => Some(l.ident(s, span)),
    }
}

/// Tells whether prefix `t` is none or a package, also as `p.this`.
fn is_package_prefix(l: &Lower, t: TypeId) -> bool {
    match *l.u.ty(t) {
        Type::NoPrefix => true,
        Type::This(c) => matches!(l.u.ty(c), Type::Package(_)),
        _ => l.u.package_of(t).is_some(),
    }
}
