// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala

use crate::Lower;
use syntax::ast::Span;
use tasty::Type;
use typer::tpd::{TNodeId, Tree};

/// Makes the qualifier that reference `t` by name leaves implicit, at `span`: `C.this` for a
/// member seen through `C.this`, the object for a member of a static object, as `Predef` for a
/// bare `hashCode` in a top-level definition (dotty's `desugarIdentPrefix`); `None` for another
/// prefix.
pub fn ident_prefix(l: &mut Lower, t: TNodeId, span: Span) -> Option<TNodeId> {
    let prefix = match *l.u.ty(l.tpd.get(t).tpe?) {
        Type::Sym(Some(p), _) | Type::TermRef(p, _) => *l.u.ty(p),
        _ => return None,
    };
    match prefix {
        Type::This(c) => {
            let c = l.u.class_symbol(c)?;
            Some(l.this(c, span))
        }
        Type::Sym(_, m) if l.u.module_class(m).is_some_and(|c| l.u.is_static_module(c)) => {
            Some(l.ident(m, span))
        }
        _ => None,
    }
}

/// Makes identifier `t` a selection on the qualifier it leaves implicit, at `span`, as
/// nscplugin's `DesugaredSelect` sees it (dotty's `desugarIdent`); whether it is one now.
pub fn qualify(l: &mut Lower, t: TNodeId, span: Span) -> bool {
    let Tree::Ident { name } = *l.tpd.tree(t) else { return matches!(l.tpd.tree(t), Tree::Select { .. }) };
    let Some(qualifier) = ident_prefix(l, t, span) else { return false };
    l.tpd.get_mut(t).tree = Tree::Select { qualifier, name };
    true
}
