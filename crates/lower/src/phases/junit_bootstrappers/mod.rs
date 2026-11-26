// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/JUnitBootstrappers.scala
//! dotty's `JUnitBootstrappers`: on Scala.js, each top-level class with `@Test` methods gets an
//! object `<Class>$scalajs$junit$bootstrapper`, the `org.scalajs.junit.Bootstrapper` the Scala.js
//! JUnit runtime loads to list and run its tests.

mod tests;

use super::casts::class_named;
use super::lazy_trees::{block, call, method};
use crate::definitions::{symbol, type_ref};
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use names::nme;
use syntax::ast::{Span, TName};
use tasty::tags::{ABSTRACT, FINAL, LAZY, OBJECT, SYNTHETIC};
use tasty::{Flags, Kind, SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// The suffix of a test class's name naming its bootstrapper, which the JUnit runtime appends.
const BOOTSTRAPPER_SUFFIX: &str = "$scalajs$junit$bootstrapper";
const TEST: &str = "org.junit.Test";
const BEFORE: &str = "org.junit.Before";
const AFTER: &str = "org.junit.After";
const BEFORE_CLASS: &str = "org.junit.BeforeClass";
const AFTER_CLASS: &str = "org.junit.AfterClass";
const BOOTSTRAPPER: &str = "org.scalajs.junit.Bootstrapper";
const INSTANCE: &str = "instance";

/// Adds the bootstrapper objects of the test classes of each package of unit `root` after its
/// statements, positioned at their end (dotty's `transformPackageDef`). A test class is a
/// class, not an object, abstract class or trait, that or whose superclasses declare a `@Test`
/// method; each test is a `@Test` method of it or of a base class. Refuses a nested test class,
/// `@Test` with arguments (`expected`, `timeout`) and a test of another result than `Unit` or
/// `Future[Try[Unit]]`.
pub fn transform(l: &mut Lower, root: TNodeId) -> Result<()> {
    let Tree::PackageDef { pid, stats } = *l.tpd.tree(root) else { return Ok(()) };
    let mut stats = l.tpd.items(stats).to_vec();
    let mut bootstrappers = Vec::new();
    for &stat in &stats {
        if matches!(l.tpd.tree(stat), Tree::PackageDef { .. }) {
            transform(l, stat)?;
            continue;
        }
        let Some(class) = l.tpd.sym(stat).filter(|_| l.tpd.class_template(stat).is_some()) else { continue };
        refuse_nested(l, stat)?;
        if is_test_class(l, class) {
            let span = l.tpd.span(stat);
            bootstrappers.push((bootstrapper(l, class, span)?, span));
        }
    }
    if bootstrappers.is_empty() {
        return Ok(());
    }

    stats.extend(bootstrappers.iter().map(|&(td, _)| td));
    let stats = l.tpd.list(&stats);
    l.tpd.get_mut(root).tree = Tree::PackageDef { pid, stats };
    l.recopy(root);
    for (td, span) in bootstrappers {
        position_as_symbols(l, td, span);
    }
    Ok(())
}

/// Gives class definition `td` span `span`, its test class's, and drops the spans of the
/// parameters of its methods, as the Scala.js back end positions classes and parameters by
/// their symbols, which have the test class's and no span.
fn position_as_symbols(l: &mut Lower, td: TNodeId, span: Span) {
    l.tpd.get_mut(td).span = span;
    let template = l.tpd.class_template(td).expect("a class template");
    for def in l.tpd.items(template.body).to_vec() {
        let Tree::DefDef { paramss, .. } = *l.tpd.tree(def) else { continue };
        for clause in l.tpd.clause_items(paramss).to_vec() {
            for p in l.tpd.items(clause).to_vec() {
                l.tpd.get_mut(p).span = Span::NONE;
            }
        }
    }
}

/// Refuses the test classes nested in class definition `td`.
fn refuse_nested(l: &mut Lower, td: TNodeId) -> Result<()> {
    let template = l.tpd.class_template(td).expect("a class template");
    for stat in l.tpd.items(template.body).to_vec() {
        let Some(class) = l.tpd.sym(stat).filter(|_| l.tpd.class_template(stat).is_some()) else { continue };
        if is_test_class(l, class) {
            return unsupported(l.tpd.span(stat), "a nested JUnit test class on Scala.js");
        }
        refuse_nested(l, stat)?;
    }
    Ok(())
}

fn is_test_class(l: &mut Lower, class: SymbolId) -> bool {
    !l.u.is_module_class(class) && !l.u.is_trait(class) && !has(l.u, class, ABSTRACT) && has_tests(l, class)
}

/// Whether `class` or a superclass of it declares a `@Test` method.
fn has_tests(l: &mut Lower, class: SymbolId) -> bool {
    let decls = l.u.decls(class).unwrap_or_default();
    if decls.into_iter().any(|m| l.u.symbol(m).kind == Kind::Def && l.u.is_annotated(m, TEST)) {
        return true;
    }
    let first = l.u.parents(class).first().copied();
    let superclass = first.and_then(|p| l.u.class_symbol(p)).filter(|&s| !l.u.is_trait(s));
    superclass.is_some_and(|s| has_tests(l, s))
}

/// The methods of `class` and of its base classes annotated `annot`, those of `class` first and
/// each name once. dotty takes them from a hash set of member names.
fn annotated_methods(l: &mut Lower, class: SymbolId, annot: &str) -> Vec<SymbolId> {
    let mut out: Vec<SymbolId> = Vec::new();
    for base in l.u.linearization(class) {
        for m in l.u.decls(base).unwrap_or_default() {
            let name = &l.u.symbol(m).name;
            if l.u.symbol(m).kind == Kind::Def
                && !out.iter().any(|&o| l.u.symbol(o).name == *name)
                && l.u.is_annotated(m, annot)
            {
                out.push(m);
            }
        }
    }
    out
}

/// The bootstrapper object of test class `test`, defined at `span` (dotty's `genBootstrapper`):
/// its module value entered beside `test`, and the definition of its class.
fn bootstrapper(l: &mut Lower, test: SymbolId, span: Span) -> Result<TNodeId> {
    let owner = l.u.symbol(test).owner.expect("a class's owner");
    let name = format!("{}{BOOTSTRAPPER_SUFFIX}", l.u.symbol(test).name);
    let class_name = format!("{name}$");
    let class_flags = Flags::default().with(OBJECT).with(SYNTHETIC).with(FINAL);
    let class = l.u.define(symbol(&class_name, Kind::Class, owner, class_flags));
    let object = type_ref(l.u, l.u.defn().object);
    let bootstrapper = known(l, BOOTSTRAPPER, span)?;
    let bootstrapper = type_ref(l.u, bootstrapper);
    l.u.set_parents(class, vec![object, bootstrapper]);
    let module_flags = Flags::default().with(OBJECT).with(SYNTHETIC).with(LAZY).with(FINAL);
    let module = l.u.define(symbol(&name, Kind::Val, owner, module_flags));
    let class_type = type_ref(l.u, class);
    l.u.set_info(module, class_type);

    let constr = constructor(l, class, span)?;
    let tests = annotated_methods(l, test, TEST);
    let companion = l.u.companion_module(test);
    let defs = vec![
        call_on_module(l, class, "beforeClass", companion, BEFORE_CLASS),
        call_on_module(l, class, "afterClass", companion, AFTER_CLASS),
        call_on_param(l, class, "before", test, BEFORE),
        call_on_param(l, class, "after", test, AFTER),
        tests::tests(l, class, &tests, span)?,
        tests::invoke_test(l, class, test, &tests, span)?,
        new_instance(l, class, test, span)?,
    ];

    let parents: Vec<TNodeId> = [object, bootstrapper].iter().map(|&p| l.type_tree(p, Span::NONE)).collect();
    let parents = l.tpd.list(&parents);
    let body = l.tpd.list(&defs);
    let template = Tree::Template { constr, parents, self_: None, body };
    let template = l.tpd.node(template, Span::NONE, None, Some(class));
    let template = l.positioned(template);
    let name = TName { name: l.names.intern(&class_name), is_type: true };
    let td = l.tpd.node(Tree::TypeDef { name, rhs: template }, Span::NONE, None, Some(class));
    Ok(l.positioned(td))
}

/// The class of full name `full`, which the JUnit runtime or the library defines.
fn known(l: &mut Lower, full: &str, span: Span) -> Result<SymbolId> {
    match class_named(l, full) {
        Some(c) => Ok(c),
        None => unsupported(span, format!("a JUnit test class without {full} on the classpath")),
    }
}

/// A synthetic method `name` of `class` with parameters `params` and result `result`.
fn new_method(
    l: &mut Lower,
    class: SymbolId,
    name: &str,
    params: &[(&str, TypeId)],
    result: TypeId,
) -> SymbolId {
    let params: Vec<_> = params.iter().map(|&(n, t)| (l.u.intern_name(n), t)).collect();
    let binder = l.u.fresh_binder();
    let info = l.u.intern_method(binder, &params, result, false, false);
    let sym = l.u.define(symbol(name, Kind::Def, class, Flags::default().with(SYNTHETIC)));
    l.u.set_info(sym, info);
    sym
}

/// The constructor of `class` calling `Object`'s (dotty's `genConstructor`).
fn constructor(l: &mut Lower, class: SymbolId, span: Span) -> Result<TNodeId> {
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
fn call_on_module(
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
fn call_on_param(l: &mut Lower, class: SymbolId, name: &str, test: SymbolId, annot: &str) -> TNodeId {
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
fn new_instance(l: &mut Lower, class: SymbolId, test: SymbolId, span: Span) -> Result<TNodeId> {
    let object = type_ref(l.u, l.u.defn().object);
    let sym = new_method(l, class, "newInstance", &[], object);
    let ctor = constructor_of(l, test, &[], span)?;
    let def = l.forwarding_def(sym, Span::NONE, |l, _, _| {
        let new = l.new_(test, Span::NONE);
        call(l, new, ctor, &[])
    });
    Ok(l.positioned(def))
}

/// The constructor of `class` with parameters of classes `params` (dotty's `resolveConstructor`).
fn constructor_of(l: &mut Lower, class: SymbolId, params: &[SymbolId], span: Span) -> Result<SymbolId> {
    for ctor in l.u.decls_named(class, nme::CONSTRUCTOR) {
        let info = l.u.info(ctor);
        let types: Vec<TypeId> = l.u.param_clauses(info).into_iter().flat_map(|(_, ps)| ps).collect();
        let classes: Vec<Option<SymbolId>> = types.into_iter().map(|t| l.u.class_symbol(t)).collect();
        if classes.len() == params.len() && classes.iter().zip(params).all(|(c, p)| *c == Some(*p)) {
            return Ok(ctor);
        }
    }
    unsupported(span, format!("{} without the constructor a JUnit bootstrapper calls", l.u.full_name(class)))
}
