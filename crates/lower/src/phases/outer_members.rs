// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ExplicitOuter.scala
//! The field `$outer` and the accessor `C$$$outer()` of a class's enclosing instance and their
//! definitions in the class.

use super::explicit_outer::{OuterInstance, outer_accessor};
use crate::Lower;
use crate::definitions::symbol;
use names::nme;
use syntax::ast::Span;
use tasty::tags::{LOCAL, PRIVATE};
use tasty::{Flags, Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// Appends the definition of field `f` to class definition `td`.
pub fn append_field(l: &mut Lower, td: TNodeId, f: SymbolId) {
    let def = field_def(l, f, Span::at(l.tpd.span(td).point()));
    append(l, td, def);
}

/// Gives anonymous local class `class`, rewritten without an accessor of its enclosing instance,
/// that accessor and the field it reads, for a method lifted out of it that needs them.
pub fn add_late_accessor(l: &mut Lower, class: SymbolId) {
    let Some(td) = l.outers.accessorless.get(&class).map(|a| a.def) else { return };
    let had = l.outers.instances[&class].field;
    let f = field(l, class);
    if had.is_none() {
        append_field(l, td, f);
    }
    let at = accessor_span(l, td);
    let def = accessor(l, class, f, at);
    l.outers.accessorless.remove(&class);
    append(l, td, def);
}

/// The position of the outer accessor of class definition `td`: the end of its template.
pub fn accessor_span(l: &Lower, td: TNodeId) -> Span {
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    Span::at(l.template_end(td).unwrap_or(l.tpd.span(template).end()).max(l.tpd.span(td).point()))
}

/// Appends definition `def` to class definition `td`.
fn append(l: &mut Lower, td: TNodeId, def: TNodeId) {
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(template) else {
        unreachable!("a template")
    };
    let stats: Vec<TNodeId> = l.tpd.items(body).iter().copied().chain([def]).collect();
    let body = l.tpd.list(&stats);
    l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
}

/// The field holding the enclosing instance of `class`, defined once.
pub fn field(l: &mut Lower, class: SymbolId) -> SymbolId {
    let OuterInstance { field, param } = l.outers.instances[&class];
    if let Some(f) = field {
        return f;
    }
    let f = l.u.define(symbol(nme::OUTER, Kind::Val, class, Flags::default().with(PRIVATE).with(LOCAL)));
    let tpe = l.u.info(param);
    l.u.set_info(f, tpe);
    l.fields.insert(f, f);
    l.outers.instances.insert(class, OuterInstance { field: Some(f), param });
    f
}

/// The definition of field `field` without initializer, at `span`.
pub fn field_def(l: &mut Lower, field: SymbolId, span: Span) -> TNodeId {
    let info = l.u.info(field);
    let tpt = l.type_tree(info, span);
    l.build().val_def(field, tpt, None, span)
}

/// `final def C$$$outer(): Outer = this.$outer` of `class`, at `span`.
pub fn accessor(l: &mut Lower, class: SymbolId, field: SymbolId, span: Span) -> TNodeId {
    let m = outer_accessor(l, class);
    let result = l.u.info(field);
    let read = l.field_ref(field, span);
    let tpt = l.type_tree(result, span);
    l.method_def(m, &[], tpt, read, span)
}
