// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/JUnitBootstrappers.scala
//! The bootstrapper's constructor, the methods calling the test class's `@BeforeClass`,
//! `@AfterClass`, `@Before` and `@After` methods, and `newInstance`.

use super::super::lazy_trees::{block, call, method};
use super::{INSTANCE, annotated_methods, constructor_of, new_method};
use crate::definitions::type_ref;
use crate::{Lower, Result};
use names::nme;
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::TNodeId;

/// The constructor of `class` calling `Object`'s (dotty's `genConstructor`).
pub fn constructor(l: &mut Lower, class: SymbolId, span: Span) -> Result<TNodeId> {
    let class_type = type_ref(l.u, class);
    let ctor = new_method(l, class, nme::CONSTRUCTOR, &[], class_type);
    let object = l.u.defn().object;
    let object_ctor = method(l, object, nme::CONSTRUCTOR, span)?;
    let object_type = type_ref(l.u, object);
    let def = l.forwarding_def(ctor, Span::NONE, |l, _, _| {
        let sup = l.super_(class, object_type, Span::NONE);
        let super_call = call(l, sup, object_ctor, &[]);
        let unit = l.unit_literal(Span::NONE);
        block(l, &[super_call], unit)
    });
    Ok(l.positioned(def))
}

/// `def name(): Unit` calling the methods of object `module` annotated `annot` (dotty's
/// `genCallOnModule`).
pub fn call_on_module(
    l: &mut Lower,
    class: SymbolId,
    name: &str,
    module: Option<SymbolId>,
    annot: &str,
) -> TNodeId {
    let unit = type_ref(l.u, l.u.defn().unit);
    let sym = new_method(l, class, name, &[], unit);
    let methods = match module.and_then(|m| l.u.module_class(m)) {
        Some(mc) => annotated_methods(l, mc, annot),
        None => Vec::new(),
    };
    let def = l.forwarding_def(sym, Span::NONE, |l, _, _| {
        let unit_literal = l.unit_literal(Span::NONE);
        let Some(module) = module else { return unit_literal };
        let calls: Vec<TNodeId> = methods
            .iter()
            .map(|&m| {
                let qual = l.ident(module, Span::NONE);
                call(l, qual, m, &[])
            })
            .collect();
        block(l, &calls, unit_literal)
    });
    l.positioned(def)
}

/// `def name(instance: Object): Unit` calling the methods of `test` annotated `annot` on
/// `instance` (dotty's `genCallOnParam`).
pub fn call_on_param(l: &mut Lower, class: SymbolId, name: &str, test: SymbolId, annot: &str) -> TNodeId {
    let (unit, object) = (type_ref(l.u, l.u.defn().unit), type_ref(l.u, l.u.defn().object));
    let sym = new_method(l, class, name, &[(INSTANCE, object)], unit);
    let methods = annotated_methods(l, test, annot);
    let test_type = type_ref(l.u, test);
    let def = l.forwarding_def(sym, Span::NONE, |l, args, _| {
        let calls: Vec<TNodeId> = methods
            .iter()
            .map(|&m| {
                let instance = l.copy_ident(args[0]);
                let cast = l.as_instance(instance, test_type);
                let cast = l.positioned(cast);
                call(l, cast, m, &[])
            })
            .collect();
        let unit_literal = l.unit_literal(Span::NONE);
        block(l, &calls, unit_literal)
    });
    l.positioned(def)
}

/// `def newInstance(): Object = new Test()` (dotty's `genNewInstance`).
pub fn new_instance(l: &mut Lower, class: SymbolId, test: SymbolId, span: Span) -> Result<TNodeId> {
    let object = type_ref(l.u, l.u.defn().object);
    let sym = new_method(l, class, "newInstance", &[], object);
    let ctor = constructor_of(l, test, &[], span)?;
    let def = l.forwarding_def(sym, Span::NONE, |l, _, _| {
        let new = l.new_(test, Span::NONE);
        call(l, new, ctor, &[])
    });
    Ok(l.positioned(def))
}
