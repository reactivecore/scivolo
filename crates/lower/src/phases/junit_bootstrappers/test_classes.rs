// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/JUnitBootstrappers.scala
//   compiler/src/dotty/tools/dotc/transform/Flatten.scala
//! The test classes of a package, as `Flatten` lifts them into it, and their names there.

use super::TEST;
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use tasty::tags::ABSTRACT;
use tasty::{Kind, SymbolId};
use typer::tpd::TNodeId;

/// Collects the definitions of the test classes of class definition `td`, a statement of a
/// package: `td` itself and those nested in objects, as dotty's `Flatten` lifts them to the
/// package. Refuses a local one and one nested in a class, which dotty fails on.
pub fn test_classes(l: &mut Lower, td: TNodeId, out: &mut Vec<TNodeId>) -> Result<()> {
    let class = l.tpd.sym(td).expect("a class's symbol");
    if is_test_class(l, class) {
        let owner = l.original_owner(class).map(|o| l.u.symbol(o).kind);
        if !matches!(owner, Some(Kind::Class | Kind::Package)) {
            return unsupported(l.tpd.span(td), "a local JUnit test class on Scala.js");
        }
        if !l.u.is_static_symbol(class) {
            return unsupported(l.tpd.span(td), "a JUnit test class nested in a class on Scala.js");
        }
        out.push(td);
    }
    let template = l.tpd.class_template(td).expect("a class template");
    for stat in l.tpd.items(template.body).to_vec() {
        if l.tpd.sym(stat).is_some() && l.tpd.class_template(stat).is_some() {
            test_classes(l, stat, out)?;
        }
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

/// The name of class `c` in its package, its owners' names joined (dotty's `flatName`).
pub fn flat_name(l: &mut Lower, c: SymbolId) -> String {
    let mut name = l.u.symbol(c).name.clone();
    let mut owner = l.u.symbol(c).owner;
    while let Some(o) = owner.filter(|&o| l.u.symbol(o).kind == Kind::Class) {
        let outer = &l.u.symbol(o).name;
        name = match l.u.is_module_class(o) {
            true => format!("{outer}{name}"),
            false => format!("{outer}${name}"),
        };
        owner = l.u.symbol(o).owner;
    }
    name
}

/// The package of class `c`.
pub fn package_of(l: &Lower, c: SymbolId) -> SymbolId {
    let mut s = c;
    while l.u.symbol(s).kind != Kind::Package {
        s = l.u.symbol(s).owner.expect("a class's owner");
    }
    s
}
