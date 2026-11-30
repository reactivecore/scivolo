// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/ExplicitJSClasses.scala
//! The exposed getters of the objects of static JS objects (dotty's `ExplicitJSClasses`, step
//! (B), scala-js/scala-js#4086).

use crate::Lower;
use crate::definitions::symbol;
use syntax::ast::Span;
use tasty::tags::{ARTIFACT, SYNTHETIC};
use tasty::{Flags, Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// The suffix of the getter exposing an object of a static JS object.
const JS_OBJECT_GETTER_SUFFIX: &str = "$jsobject";

/// Tells whether `stat` of a static JS object defines an object JS sees (dotty's
/// `isExposedModule`), and returns its value's symbol.
pub fn exposed_object(l: &Lower, stat: TNodeId) -> Option<SymbolId> {
    let s = l.tpd.sym(stat).filter(|_| matches!(l.tpd.tree(stat), Tree::ValDef { .. }))?;
    (l.u.is_module(s) && !l.u.symbol(s).is_private()).then_some(s)
}

/// Generates at `span` the getter `def M$jsobject: AnyRef = M` of object `module` of definition
/// `def` in static JS object `class`, which JS sees under the JS name of the object; its result
/// type tree at the object's definition, where JS sees it.
pub fn js_object_getter(
    l: &mut Lower,
    class: SymbolId,
    (module, def): (SymbolId, TNodeId),
    span: Span,
) -> TNodeId {
    let name = format!("{}{JS_OBJECT_GETTER_SUFFIX}", l.u.symbol(module).name);
    let flags = Flags::default().with(SYNTHETIC).with(ARTIFACT);
    let getter = l.u.define(symbol(&name, Kind::Def, class, flags));
    l.js_class_fields.insert(getter, module);
    let any_ref = l.u.class_ref(tasty::defn::OBJECT);
    let binder = l.u.fresh_binder();
    let info = l.u.intern_method(binder, &[], any_ref, false, false);
    l.u.set_info(getter, info);
    let rhs = l.ident(module, span);
    let tpt = l.type_tree(any_ref, l.tpd.span(def));
    l.build().def_def(getter, &[&[]], tpt, Some(rhs), span)
}
