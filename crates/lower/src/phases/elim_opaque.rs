// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ElimOpaque.scala
//! Opaque types turned into aliases (dotty's `ElimOpaque`), `==` and `!=` on their values
//! resolved again with the underlying types.

use super::walk::subtrees;
use crate::codegen::callee::is_primitive;
use crate::{Lower, Result};
use names::nme;
use syntax::ast::Span;
use tasty::tags::OPAQUE;
use tasty::{SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree};

/// Resolves the calls of `Any`'s `==` and `!=` under `root` on values of opaque types again with the
/// underlying types (dotty's `ElimOpaque.transformApply`), before captured variables of opaque types
/// become fields `elem` of their primitive types.
pub fn resolve_equalities(l: &mut Lower, root: TNodeId) -> Result<()> {
    let mut equalities = Vec::new();
    for t in subtrees(l.tpd, root) {
        let Tree::Apply { fun, .. } = *l.tpd.tree(t) else { continue };
        let Tree::Select { qualifier, .. } = *l.tpd.tree(fun) else { continue };
        let any = Some(l.u.defn().any);
        let equality = l.tpd.sym(fun).filter(|&s| {
            l.u.symbol(s).owner == any && matches!(l.u.symbol(s).name.as_str(), nme::EQ | nme::NE)
        });
        if let Some(s) = equality.filter(|_| is_opaque(l, l.tpd.tpe(qualifier))) {
            equalities.push((t, s, qualifier));
        }
    }
    for (t, s, qualifier) in equalities {
        resolve_equality(l, t, s, qualifier)?;
    }
    Ok(())
}

/// Call `t` of `==` or `!=` (`s`) on `qualifier` of an opaque type whose underlying type is a
/// primitive value class made a call of that class's method taking the argument's class, if it
/// has one, else left a call of `Any`'s method (dotty's `applyOverloaded`).
fn resolve_equality(l: &mut Lower, t: TNodeId, s: SymbolId, qualifier: TNodeId) -> Result<()> {
    let Tree::Apply { args, .. } = *l.tpd.tree(t) else { return Ok(()) };
    let tpe = l.tpd.tpe(qualifier);
    let Some(class) = primitive_class(l, tpe) else { return Ok(()) };
    let arg = match *l.tpd.items(args) {
        [arg] => {
            let tpe = l.tpd.tpe(arg);
            primitive_class(l, tpe)
        }
        _ => None,
    };
    let name = l.u.symbol(s).name.clone();
    let method = l.u.decls_named(class, &name).into_iter().find(|&m| {
        let info = l.u.info(m);
        let param = l.u.method(info).and_then(|mt| mt.params.first().map(|&(_, p)| p));
        arg.is_some() && param.is_some_and(|p| l.u.class_symbol(p) == arg)
    });
    let Some(method) = method else { return Ok(()) };
    let select = l.select(qualifier, method, Span::NONE);
    l.positioned(select);
    let node = l.tpd.get_mut(t);
    (node.tree, node.span) = (Tree::Apply { fun: select, args }, Span::NONE);
    l.positioned(t);
    Ok(())
}

/// The primitive value class of `t`, widened and dealiased, also through opaque types read from
/// TASTy, or of a side of the intersection it is, as `Int` of `Int & Tag`.
fn primitive_class(l: &mut Lower, t: TypeId) -> Option<SymbolId> {
    let widened = l.u.widen(t);
    let dealiased = l.u.dealias_opaque(widened);
    if let Type::And(a, b) = *l.u.ty(dealiased) {
        return primitive_class(l, a).or_else(|| primitive_class(l, b));
    }
    l.u.class_symbol(dealiased).filter(|&c| is_primitive(&l.u.full_name(c)))
}

/// Whether `t`, widened and dealiased, refers to an opaque type, applied to arguments or not.
fn is_opaque(l: &mut Lower, t: TypeId) -> bool {
    let t = l.u.widen(t);
    let t = l.u.dealias(t);
    let tycon = l.u.applied(t).map_or(t, |(tycon, _)| tycon);
    l.u.referenced(tycon)
        .is_some_and(|s| l.u.symbol(s).kind == tasty::Kind::Type && l.u.symbol(s).flags.has(OPAQUE))
}
