// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PatternMatcher.scala
//! The tests of enclosing instances in type patterns (dotty's `PatternMatcher.addOuterTest`).

use super::explicit_outer::enclosing_instance;
use super::local_free::{enclosing_class, is_local};
use super::outer_traits::outer_class;
use crate::Lower;
use tasty::{Type, TypeId};

/// Why a type test against `target` cannot be lowered: a path through an enclosing instance, or
/// in a match a class that may test its enclosing instance.
pub fn unsupported_test(l: &mut Lower, target: TypeId, in_match: bool) -> Option<&'static str> {
    if through_enclosing_instance(l, target) {
        return Some("type tests of paths through an enclosing instance");
    }
    let widened = l.u.widen(target);
    let dealiased = l.u.dealias(widened);
    let inner = l.u.class_symbol(dealiased).is_some_and(|c| outer_class(l, c).is_some() && !is_local(l, c));
    let tested = outer_test(l, target).is_some();
    (in_match && inner && !tested).then_some("patterns of classes in classes")
}

/// Tells whether singleton type `target` is a path from `C.this` of a class `C` that is no static
/// owner, no value class and not the class, or a base class of the class, of the method erasure
/// is in.
fn through_enclosing_instance(l: &mut Lower, target: TypeId) -> bool {
    let mut tp = l.u.dealias(target);
    if !super::type_tests::singletons::is_singleton(l, tp) {
        return false;
    }
    while let Type::Sym(Some(p), _) | Type::TermRef(p, _) = *l.u.ty(tp) {
        tp = p;
    }
    let Some(this) = l.u.this_of(tp) else { return false };
    let Some(c) = l.u.class_symbol(this) else { return false };
    if l.u.is_static_owner(c) || l.u.value_class(this).is_some() {
        return false;
    }
    let class = l.erasure_owner.map(|m| enclosing_class(l, m));
    class.is_none_or(|class| class != c && !l.u.derives_from(class, c))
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

/// The test of the enclosing instance of a value of type `p.C` of a class `C`, `None` if `C` has
/// no enclosing instance or `p` is neither a singleton nor a class type.
pub fn outer_test(l: &mut Lower, target: TypeId) -> Option<OuterTest> {
    let target = l.u.dealias(target);
    let target = l.u.applied(target).map_or(target, |(tycon, _)| tycon);
    let Some((Some(pre), c)) = l.u.sym_ref(target) else { return None };
    if !l.u.is_class(c) || outer_class(l, c).is_none() {
        return None;
    }
    let has_field = l.u.is_trait(c) || enclosing_instance(l, c).is_some();
    if super::type_tests::singletons::is_singleton(l, pre) {
        return has_field.then_some(OuterTest::Is(pre));
    }
    let base = l.u.class_symbol(pre)?;
    let owner = l.u.symbol(c).owner.expect("a class's owner");
    match l.u.derives_from(owner, base) {
        true => Some(OuterTest::Nothing),
        false => has_field.then_some(OuterTest::Has(pre)),
    }
}
