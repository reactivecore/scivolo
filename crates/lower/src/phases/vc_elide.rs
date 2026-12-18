// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/VCElideAllocations.scala
//! dotty's `VCElideAllocations` on the trees `Erasure` types: `new C(u).value()` is `u`, and
//! `new C(a) == new C(b)` is `a == b` unless `C` has an `equals` of its own, for a value class `C`.

use super::adapt::erased_type;
use super::casts::class_named;
use crate::Lower;
use crate::symbols::has;
use names::nme;
use syntax::ast::Span;
use tasty::tags::SYNTHETIC;
use tasty::{Erased, Kind, SymbolId};
use typer::tpd::{Mark, TNodeId, Tree};

/// `t` without the allocation of a value class it undoes at once.
pub fn elided(l: &mut Lower, t: TNodeId) -> TNodeId {
    let Tree::Apply { fun, args } = *l.tpd.tree(t) else { return t };
    let (&Tree::Select { qualifier, .. }, Some(m)) = (l.tpd.tree(fun), l.tpd.sym(fun)) else { return t };
    let Some((class, u)) = new_with_arg(l, qualifier) else { return t };
    let Some(value) = l.u.underlying(class) else { return t };
    let args = l.tpd.items(args).to_vec();
    if args.is_empty() && value == m {
        return u;
    }
    let [other] = args[..] else { return t };
    match new_with_arg(l, other) {
        Some((c, v)) if c == class && m == l.defs.any_eq && !has_own_equals(l, class) => {
            let span = l.tpd.span(u).union(l.tpd.span(v));
            let span = Span::new(span.start(), span.end(), span.start());
            let (u, v) = (boxed_value(l, qualifier, u), boxed_value(l, other, v));
            let eq = equal_values(l, u, v);
            l.tpd.get_mut(eq).span = span;
            eq
        }
        _ => t,
    }
}

/// The class and argument of `new C(u)`, also ascribed or in a block without statements.
fn new_with_arg(l: &Lower, t: TNodeId) -> Option<(SymbolId, TNodeId)> {
    match *l.tpd.tree(t) {
        Tree::Typed { expr, .. } => return new_with_arg(l, expr),
        Tree::Block { stats, expr } if l.tpd.items(stats).is_empty() => return new_with_arg(l, expr),
        _ => {}
    }
    let Tree::Apply { mut fun, args } = *l.tpd.tree(t) else { return None };
    if let Tree::TypeApply { fun: inner, .. } = *l.tpd.tree(fun) {
        fun = inner;
    }
    let Tree::Select { qualifier, .. } = *l.tpd.tree(fun) else { return None };
    let ctor = l.tpd.sym(fun).filter(|&c| l.u.is_constructor(c))?;
    if !matches!(l.tpd.tree(qualifier), Tree::New { .. }) {
        return None;
    }
    let &[u] = l.tpd.items(args) else { return None };
    Some((l.u.symbol(ctor).owner?, u))
}

/// The value that `new C(arg)`, erasure's boxing `t` of it, ascribes the erased type of `C`'s
/// type parameter, e.g. `x` of class `java.lang.Double` in `new C(x: Object)`; else `arg`.
fn boxed_value(l: &mut Lower, t: TNodeId, arg: TNodeId) -> TNodeId {
    let Tree::Typed { expr, .. } = *l.tpd.tree(arg) else { return arg };
    let own = erased_type(l, expr).full();
    let generic = matches!(own, Erased::Class(_) | Erased::Array(_)) && own != erased_type(l, arg);
    if generic && l.tpd.has_mark(t, Mark::BoxedType) { expr } else { arg }
}

/// Whether value class `class` has or inherits an `equals` it did not get synthesized.
fn has_own_equals(l: &mut Lower, class: SymbolId) -> bool {
    let defn = l.u.defn();
    let plain = [defn.any, defn.object];
    l.u.member(class, nme::EQUALS).into_iter().any(|m| {
        let s = l.u.symbol(m);
        s.kind == Kind::Def && !s.owner.is_some_and(|o| plain.contains(&o)) && !has(l.u, m, SYNTHETIC)
    })
}

/// `a == b` with the `==` of `a`'s erased class taking `b`'s erased type, else `Any`'s (dotty's
/// `applyOverloaded`).
fn equal_values(l: &mut Lower, a: TNodeId, b: TNodeId) -> TNodeId {
    let (ea, eb) = (erased_type(l, a).full(), erased_type(l, b).full());
    let name = match ea {
        Erased::Class(name) => Some(name),
        _ => ea.primitive_class().map(|p| p.full_name.to_owned()),
    };
    let class = name.and_then(|n| class_named(l, &n));
    let ops = class.map(|c| l.u.decls_named(c, nme::EQ)).unwrap_or_default();
    let op = ops.into_iter().find(|&m| l.u.erased_method(m).0 == [eb.clone()]);
    l.call(a, op.unwrap_or(l.defs.any_eq), &[b])
}
