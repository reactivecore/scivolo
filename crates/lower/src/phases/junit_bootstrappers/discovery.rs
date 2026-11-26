// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/JUnitBootstrappers.scala
//! The test classes of a unit and the annotated methods of a test class.

use super::TEST;
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use syntax::ast::Span;
use tasty::tags::{ABSTRACT, PRIVATE};
use tasty::{Kind, SymbolId};
use typer::tpd::TNodeId;

/// Collects the test classes defined by statement `stat` of a package and in the bodies of the
/// classes and objects it defines, each with the span of its definition, as dotty sees them
/// after `Flatten`. Refuses a local test class, and one nested in a class or trait as dotty does.
pub fn test_classes(l: &mut Lower, stat: TNodeId, out: &mut Vec<(SymbolId, Span)>) -> Result<()> {
    let Some(class) = l.tpd.sym(stat).filter(|_| l.tpd.class_template(stat).is_some()) else { return Ok(()) };
    if is_test_class(l, class) {
        let original = l.original_owner(class).map(|o| l.u.symbol(o).kind);
        if !matches!(original, Some(Kind::Class | Kind::Package)) {
            return unsupported(l.tpd.span(stat), "a local JUnit test class on Scala.js");
        }
        let owner = l.u.symbol(class).owner.expect("a class's owner");
        if !l.u.symbol(owner).is_package() && !l.u.is_static_module(owner) {
            return unsupported(l.tpd.span(stat), "a JUnit test class nested in a class or trait");
        }
        out.push((class, l.tpd.span(stat)));
    }

    let template = l.tpd.class_template(stat).expect("a class template");
    for inner in l.tpd.items(template.body).to_vec() {
        test_classes(l, inner, out)?;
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

/// Lists the methods of `class` and the non-private ones of its base classes annotated `annot`
/// that no method of a class before theirs in the linearization overrides, those of `class`
/// first. dotty takes them from a hash set of member names.
pub fn annotated_methods(l: &mut Lower, class: SymbolId, annot: &str) -> Vec<SymbolId> {
    let site = l.u.this_type(class);
    let (mut members, mut out): (Vec<SymbolId>, Vec<SymbolId>) = (Vec::new(), Vec::new());
    for base in l.u.linearization(class) {
        let visible = members.len();
        for m in l.u.decls(base).unwrap_or_default() {
            if l.u.symbol(m).kind != Kind::Def || base != class && has(l.u, m, PRIVATE) {
                continue;
            }
            let name = l.u.symbol(m).name.clone();
            let overridden =
                members[..visible].iter().any(|&o| l.u.symbol(o).name == name && l.u.matches(site, o, m));
            if overridden {
                continue;
            }
            members.push(m);
            if l.u.is_annotated(m, annot) {
                out.push(m);
            }
        }
    }
    out
}
