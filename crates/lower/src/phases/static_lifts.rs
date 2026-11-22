// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LambdaLift.scala
//! On Scala.js, the methods lifted from lambdas of `@static` methods: `@static` members of the
//! object, referred to through its `this`, which `SelectStatic` keeps as a statement.

use crate::Lower;
use syntax::ast::Span;
use tasty::{Kind, SymbolId};
use typer::tpd::TNodeId;

/// On Scala.js, makes method `m` lifted from local function `local` of an `@static` method an
/// `@static` member moved from that method's object (dotty's `isLocalToScalaStatic`).
pub fn mark(l: &mut Lower, m: SymbolId, local: SymbolId) {
    if l.backend != crate::Backend::Js {
        return;
    }
    let owners = std::iter::successors(l.u.symbol(local).owner, |&o| l.u.symbol(o).owner);
    let terms: Vec<SymbolId> = owners.take_while(|&o| !l.u.is_class(o)).collect();
    let Some(object) = terms.into_iter().find_map(|o| l.moved_from.get(&o).copied()) else { return };
    let annotation =
        super::casts::class_named(l, tasty::defn::STATIC_ANNOT).expect("scala.annotation.static");
    l.u.annotate(m, annotation);
    l.moved_from.insert(m, object);
}

/// On the JVM, the object class that local function `local` of an `@static` method stays in when
/// it is not local to that method by methods only, as a lambda in a local `val` (dotty's
/// `logicalOwner` before `MoveStatics`, `isLocalToScalaStatic`).
pub fn object_home(l: &Lower, local: SymbolId) -> Option<SymbolId> {
    if l.backend == crate::Backend::Js {
        return None;
    }
    let owners = std::iter::successors(l.u.symbol(local).owner, |&o| l.u.symbol(o).owner);
    let terms: Vec<SymbolId> = owners.take_while(|&o| !l.u.is_class(o)).collect();
    let object = terms.iter().find_map(|o| l.moved_from.get(o).copied())?;
    let by_methods =
        terms.iter().take_while(|&&o| l.u.symbol(o).kind == Kind::Def).any(|o| l.moved_from.contains_key(o));
    (!by_methods).then_some(object)
}

/// Refers to lifted static method `m` at `span`: through the `this` of the object `mark` made it
/// a member of, at the start of `span`, else by identifier.
pub fn reference(l: &mut Lower, m: SymbolId, span: Span) -> TNodeId {
    match l.moved_from.get(&m).copied() {
        Some(object) => {
            let this = l.this(object, span.start_pos());
            l.select(this, m, span)
        }
        None => l.ident(m, span),
    }
}
