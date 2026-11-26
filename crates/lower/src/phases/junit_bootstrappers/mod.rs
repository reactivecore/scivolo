// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/JUnitBootstrappers.scala
//! dotty's `JUnitBootstrappers`: on Scala.js, each class with `@Test` methods gets an
//! object `<Class>$scalajs$junit$bootstrapper`, the `org.scalajs.junit.Bootstrapper` the Scala.js
//! JUnit runtime loads to list and run its tests.

mod lifecycle;
mod test_classes;
mod tests;

use test_classes::{flat_name, package_of};

use super::casts::class_named;
use crate::definitions::{symbol, type_ref};
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use names::nme;
use syntax::ast::{Span, TName};
use tasty::tags::{FINAL, LAZY, OBJECT, PRIVATE, SYNTHETIC};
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
/// method; each test is a `@Test` method of it or of a base class. A test class nested in
/// objects gets its bootstrapper in the package, named by its flat name. Refuses a test class
/// nested in a class, `@Test` arguments other than `expected = classOf[E]` and `timeout = <literal>` (as dotty
/// does), and a test of another result than `Unit` or `Future[Try[Unit]]` (as dotty does).
pub fn transform(l: &mut Lower, root: TNodeId) -> Result<()> {
    let Tree::PackageDef { pid, stats } = *l.tpd.tree(root) else { return Ok(()) };
    let mut stats = l.tpd.items(stats).to_vec();
    let mut bootstrappers = Vec::new();
    for &stat in &stats {
        if matches!(l.tpd.tree(stat), Tree::PackageDef { .. }) {
            transform(l, stat)?;
            continue;
        }
        if l.tpd.sym(stat).is_none() || l.tpd.class_template(stat).is_none() {
            continue;
        }
        let mut tests = Vec::new();
        test_classes::test_classes(l, stat, &mut tests)?;
        for td in tests {
            let (class, span) = (l.tpd.sym(td).expect("a class's symbol"), l.tpd.span(td));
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

/// The methods annotated `annot` among the members of `class`: its methods and the non-private
/// ones of its base classes not overridden, of `class` first. dotty takes them from a hash set of
/// member names.
fn annotated_methods(l: &mut Lower, class: SymbolId, annot: &str) -> Vec<SymbolId> {
    let mut members: Vec<(String, Vec<tasty::Erased>, SymbolId)> = Vec::new();
    for base in l.u.linearization(class) {
        for m in l.u.decls(base).unwrap_or_default() {
            if l.u.symbol(m).kind != Kind::Def || base != class && has(l.u, m, PRIVATE) {
                continue;
            }
            let (name, (params, _)) = (l.u.symbol(m).name.clone(), l.u.erased_method(m));
            if !members.iter().any(|(n, ps, _)| *n == name && *ps == params) {
                members.push((name, params, m));
            }
        }
    }
    members.into_iter().map(|(_, _, m)| m).filter(|&m| l.u.is_annotated(m, annot)).collect()
}

/// The bootstrapper object of test class `test`, defined at `span` (dotty's `genBootstrapper`):
/// its module value entered beside `test`, and the definition of its class.
fn bootstrapper(l: &mut Lower, test: SymbolId, span: Span) -> Result<TNodeId> {
    let owner = package_of(l, test);
    let name = format!("{}{BOOTSTRAPPER_SUFFIX}", flat_name(l, test));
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

    let constr = lifecycle::constructor(l, class, span)?;
    let tests = annotated_methods(l, test, TEST);
    let companion = l.u.companion_module(test);
    let defs = vec![
        lifecycle::call_on_module(l, class, "beforeClass", companion, BEFORE_CLASS),
        lifecycle::call_on_module(l, class, "afterClass", companion, AFTER_CLASS),
        lifecycle::call_on_param(l, class, "before", test, BEFORE),
        lifecycle::call_on_param(l, class, "after", test, AFTER),
        tests::tests(l, class, &tests, span)?,
        tests::invoke_test(l, class, test, &tests, span)?,
        lifecycle::new_instance(l, class, test, span)?,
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
