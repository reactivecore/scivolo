// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/transform/PatternMatcher.scala
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala
//! The tests of enclosing instances in type patterns (dotty's `PatternMatcher.addOuterTest`), and
//! the type tests of paths through enclosing instances.

use super::explicit_outer::{enclosing_instance, terms};
use super::local_free::{enclosing_class, is_local};
use super::outer_traits::outer_class;
use super::type_tests::singletons::{is_instance, singleton, singleton_in};
use crate::Lower;
use tasty::{SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// Why a type test against `target` in the method `Erasure` types cannot be lowered: a path
/// through an enclosing instance `lower_paths` left, or in a match a class that may test its
/// enclosing instance.
pub fn unsupported_test(l: &mut Lower, target: TypeId, in_match: bool) -> Option<&'static str> {
    let dealiased = l.u.dealias(target);
    if let Some(value) = singleton(l, dealiased) {
        let class = l.erasure.owner.map(|m| enclosing_class(l, m));
        if outer_root(l, value, class).is_some() {
            return Some("type tests of paths through an enclosing instance");
        }
    }
    let widened = l.u.widen(target);
    let dealiased = l.u.dealias(widened);
    let inner = l.u.class_symbol(dealiased).is_some_and(|c| outer_class(l, c).is_some() && !is_local(l, c));
    let tested = outer_test(l, target).is_some();
    (in_match && inner && !tested).then_some("patterns of classes in classes")
}

/// Makes each type test `x.isInstanceOf[p.type]` in class definition `td` of a path `p` through
/// an enclosing instance `x eq p` (`p == x` for a value not of a class), for `ExplicitOuter` to
/// read `p` through the enclosing instances (dotty's `TypeTestsCasts.transformTypeTest` of a
/// singleton with `tpd.ref`'s `followOuterLinks`).
pub fn lower_paths(l: &mut Lower, td: TNodeId) {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    for t in terms(l, td, false) {
        let Tree::TypeApply { fun, args } = *l.tpd.tree(t) else { continue };
        let Tree::Select { qualifier: expr, .. } = *l.tpd.tree(fun) else { continue };
        if l.tpd.sym(fun) != Some(l.defs.is_instance_of) {
            continue;
        }
        let target = l.tpd.tpe(l.tpd.items(args)[0]);
        let target = l.u.dealias(target);
        let Some(value) = singleton_in(l, target, Some(class)) else { continue };
        if outer_root(l, value, Some(class)).is_none() {
            continue;
        }
        let span = l.tpd.span(t);
        let test = is_instance(l, expr, target, Some(value)).expect("a singleton's test");
        l.copy_node(t, test);
        l.tpd.get_mut(t).span = span;
    }
}

/// The `this` that path `value` in class `class` starts with, if of a class reached through
/// enclosing instances: no static owner, no value class, neither `class` nor a base class of it;
/// any non-static one if `class` is unknown.
pub fn outer_root(l: &mut Lower, value: TNodeId, class: Option<SymbolId>) -> Option<TNodeId> {
    let mut root = value;
    while let Tree::Select { qualifier, .. } = *l.tpd.tree(root) {
        root = qualifier;
    }
    let (Tree::This { .. }, Some(c)) = (l.tpd.tree(root), l.tpd.sym(root)) else { return None };
    let c_ref = crate::definitions::type_ref(l.u, c);
    if l.u.is_static_owner(c) || l.u.value_class(c_ref).is_some() {
        return None;
    }
    class.is_none_or(|class| class != c && !l.u.derives_from(class, c)).then_some(root)
}

/// What a match tests of the enclosing instance of a value of type `p.C`.
pub enum OuterTest {
    /// It is `p`, a singleton.
    Is(TypeId),
    /// It has class type `p`.
    Has(TypeId),
    /// Nothing: the owner of `C` derives from the class of `p`.
    Nothing,
}

/// The test of the enclosing instance of a value of type `p.C` of a class `C`, also a reference
/// by name read from TASTy, `None` if `C` has no enclosing instance or `p` is neither a singleton
/// nor a class type.
pub fn outer_test(l: &mut Lower, target: TypeId) -> Option<OuterTest> {
    let target = l.u.dealias(target);
    let target = l.u.applied(target).map_or(target, |(tycon, _)| tycon);
    let (pre, c) = match (l.u.sym_ref(target), l.u.type_ref(target)) {
        (Some((Some(pre), c)), _) => (pre, c),
        (None, Some((pre, name))) => (pre, l.u.resolve(pre, name, true)?),
        _ => return None,
    };
    if !l.u.is_class(c) || outer_class(l, c).is_none() {
        return None;
    }
    let has_field = l.u.is_trait(c) || enclosing_instance(l, c).is_some();
    if l.u.is_singleton(pre) {
        return has_field.then_some(OuterTest::Is(pre));
    }
    let base = l.u.class_symbol(pre)?;
    let owner = l.u.symbol(c).owner.expect("a class's owner");
    match l.u.derives_from(owner, base) {
        true => Some(OuterTest::Nothing),
        false => has_field.then_some(OuterTest::Has(pre)),
    }
}
