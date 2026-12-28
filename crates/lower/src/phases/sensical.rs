// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala
//! Whether a type test can hold (dotty's `TypeTestsCasts.checkSensical`): not if the tested
//! value's class is final and no subclass of the tested class, or the two are unrelated classes.

use super::casts::class_named;
use super::type_tests::Site;
use crate::Lower;
use syntax::ast::Span;
use syntax::diag::{ErrorMessageId, Message, MessageId, Phase};
use tasty::defn::PrimitiveClass;
use tasty::{Erased, SymbolId, Type, TypeId};

/// Determines why a value of type `tpe` cannot be an instance of erased class `test`, the box
/// class of primitive `unboxed` if they differ: none if it can, else the reason dotty's warning
/// `this will always yield false since …` gives for the first class of `tpe` it finds.
pub fn never_instance(l: &mut Lower, tpe: TypeId, test: &Erased, unboxed: &Erased) -> Option<String> {
    let test = class_of(l, test)?;
    let unboxed = class_of(l, unboxed).unwrap_or(test);
    let found = found_classes(l, tpe);
    let mut first = None;
    for f in found.into_iter().rev() {
        let why = check(l, f?, test, unboxed)?;
        first.get_or_insert(why);
    }
    let why = first?;
    let widened = l.u.widen(tpe);
    let shown = l.u.show_user(widened);
    let kind = if l.u.is_trait(test) { "trait" } else { "class" };
    let class = format!("{kind} {}", l.u.symbol(test).name);
    Some(match why {
        Never::NotSubclass => format!("type {shown} is not a subclass of {class}"),
        Never::Unrelated => format!("type {shown} and {class} are unrelated"),
    })
}

/// Reports a type test at `at` that never holds for reason `why` unless `site` says not to: in a
/// pattern as the error `Unreachable case`, else as the warning `this will always yield false`,
/// both of erasure.
pub fn report_never(l: &mut Lower, at: Span, why: String, site: Site) {
    if !site.flag_unrelated {
        return;
    }
    let before = l.warnings.items.len();
    report_never_now(l, at, why, site.in_match);
    l.warnings.items[before..].iter_mut().for_each(|d| d.phase = Phase::Erasure);
}

fn report_never_now(l: &mut Lower, at: Span, why: String, in_match: bool) {
    if in_match {
        let code = ErrorMessageId::MatchCaseUnreachable;
        let id = MessageId { code, kind: "Match case Unreachable", explained: true };
        l.report_error(at, Message { text: "Unreachable case".into(), id: Some(id) });
    } else {
        let text = format!("this will always yield false since {why}");
        l.warnings.warning_at(at.start(), at.end(), at.point(), text);
    }
}

/// Why a value of a class is never an instance of another.
enum Never {
    /// The value's class is final and does not derive from the other.
    NotSubclass,
    /// Neither class derives from the other, and one is final or neither is a trait.
    Unrelated,
}

fn check(l: &mut Lower, found: SymbolId, test: SymbolId, unboxed: SymbolId) -> Option<Never> {
    let b = l.u.defn();
    if [b.any, b.object, b.any_ref, b.matchable].contains(&found) {
        return None;
    }
    if !checkable(l, found, test) || l.u.derives_from(found, test) {
        return None;
    }
    let unrelated = !l.u.derives_from(test, found)
        && !l.u.derives_from(unboxed, found)
        && (l.u.is_class_final_as_in_jdk(test) || !l.u.is_trait(test) && !l.u.is_trait(found));
    if l.u.is_class_final_as_in_jdk(found) {
        Some(Never::NotSubclass)
    } else {
        unrelated.then_some(Never::Unrelated)
    }
}

/// Whether tests of values of class `found` for class `test` can be decided statically.
fn checkable(l: &mut Lower, found: SymbolId, test: SymbolId) -> bool {
    let (found_prim, test_prim) = (l.u.is_primitive_value_class(found), l.u.is_primitive_value_class(test));
    found_prim == test_prim
        && !is_value_class(l, found)
        && !is_value_class(l, test)
        && !might_be_subtype_at_runtime(l, &l.u.full_name(found), &l.u.full_name(test))
}

/// Whether a value of the class of binary name `c` can be an instance of class `sup` at runtime
/// though `c` does not derive from it: on Scala.js, numeric classes or their boxes, as numbers
/// are JS numbers (dotty's `SJSPlatform.typeMightBeSubtypeAtRuntime`).
pub fn might_be_subtype_at_runtime(l: &Lower, c: &str, sup: &str) -> bool {
    l.backend == crate::Backend::Js
        && PrimitiveClass::is_numeric_or_boxed(c)
        && PrimitiveClass::is_numeric_or_boxed(sup)
}

/// The classes a value of type `tpe` may have, `None` for a type without one class: those of each
/// operand of a union, each combination of those of an intersection's operands (dotty's
/// `foundClasses`).
fn found_classes(l: &mut Lower, tpe: TypeId) -> Vec<Option<SymbolId>> {
    let tpe = l.u.widen(tpe);
    let tpe = l.u.dealias(tpe);
    match *l.u.ty(tpe) {
        Type::Or(a, b, _) => [found_classes(l, a), found_classes(l, b)].concat(),
        Type::And(a, b) => {
            let (left, right) = (found_classes(l, a), found_classes(l, b));
            let pairs = left.iter().flat_map(|&a| right.iter().map(move |&b| a.zip(b)));
            pairs.map(|pair| pair.and_then(|(a, b)| common_class(l, a, b))).collect()
        }
        _ => vec![effective_class(l, tpe)],
    }
}

/// The class of the values of both classes `a` and `b`: the one deriving from the other, if any.
fn common_class(l: &mut Lower, a: SymbolId, b: SymbolId) -> Option<SymbolId> {
    if l.u.derives_from(a, b) { Some(a) } else { l.u.derives_from(b, a).then_some(b) }
}

/// The class of type `tpe`, of a refinement its parent's, `AnyVal` as `Any` and `*:` as its
/// erasure's (dotty's `effectiveClass`).
fn effective_class(l: &mut Lower, tpe: TypeId) -> Option<SymbolId> {
    let mut class = l.u.class_symbol(tpe).or_else(|| l.u.least_class(tpe))?;
    if l.is_known(class, crate::definitions::Known::Pair) {
        class = match l.u.erase(tpe) {
            Erased::Class(name) => class_named(l, &name)?,
            _ => return None,
        };
    }
    Some(if Some(class) == l.u.defn().any_val { l.u.defn().any } else { class })
}

fn class_of(l: &mut Lower, e: &Erased) -> Option<SymbolId> {
    match e {
        Erased::Prim(p) => class_named(l, p.full_name),
        Erased::Class(name) => class_named(l, name),
        _ => None,
    }
}

/// Whether `c` is a user value class (a subclass of `AnyVal` that is not primitive).
fn is_value_class(l: &mut Lower, c: SymbolId) -> bool {
    let Some(any_val) = l.u.defn().any_val else { return false };
    c != any_val && l.u.derives_from(c, any_val) && !l.u.is_primitive_value_class(c)
}
