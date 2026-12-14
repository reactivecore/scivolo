// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeBodyBuilder.scala
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//   compiler/src/dotty/tools/dotc/config/JavaPlatform.scala
// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenExpr.scala

use crate::{Backend, Lower, Result};
use syntax::ast::constant::Constant;
use tasty::defn::PrimitiveClass;
use tasty::tags::FINAL;
use tasty::{Erased, SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// The `BoxesRunTime` method comparing two values that may be boxed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Comparator {
    /// `equals(Object, Object)`.
    Objects,
    /// `equalsNumNum(Number, Number)`.
    NumNum,
    /// `equalsNumChar(Number, Character)`.
    NumChar,
    /// `equalsNumObject(Number, Object)`.
    NumObject,
}

/// What `left == right` on references compiles to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EqEq {
    /// A static call of `BoxesRunTime`.
    Boxes(Comparator),
    /// `operand eq null`, the other operand being the literal `null`.
    IsNull(TNodeId),
    /// `left.equals(right)`, `left` known not to be `null`.
    Equals,
    /// `left eq right`, `left` a `String` (Scala.js, whose strings are primitive).
    SameString,
    /// `if (left eq null) right eq null else left.equals(right)` (`Objects.equals` on the JVM).
    NullSafeEquals,
}

/// Decides how `left == right` on references compiles (dotty's `genEqEqPrimitive`, Scala
/// Native's `genClassUniversalEquality`); `js_operand` tells whether either side is of a JS type.
///
/// - Both sides may be boxed numbers, characters or booleans at run time (of `Any`, `Number`,
///   `Comparable`, …) and are not of one final class: `BoxesRunTime`. On Scala.js also if either
///   side is of a JS type, or both are `java.lang.Double` or `Float`, whose `equals` differ from
///   `==` for `NaN` and `-0.0`; it picks `equalsNumNum`, `equalsNumChar` or `equalsNumObject` by
///   the classes, where the JVM and Scala Native test conformance to a class info, which never
///   holds, and call `equals`.
/// - `x == null`, `null == x` (the JVM and Scala Native; Scala.js tests its generated operands
///   before): `x eq null`.
/// - `"a" == x`, `O == x` for an object `O`: `equals` without a null test (not Scala.js).
/// - `s == x` for a `String` `s` on Scala.js: `eq`.
/// - Else `equals` after a null test.
pub fn eq_eq(l: &mut Lower, left: TNodeId, right: TNodeId, js_operand: bool) -> Result<EqEq> {
    let eq = l.equality()?;
    let js = l.backend == Backend::Js;
    let (lc, rc) = (erased_class(l, left), erased_class(l, right));

    if js_operand || must_use_any_comparator(l, (left, lc), (right, rc), js) {
        let derives = |l: &mut Lower, c: Option<SymbolId>, base| c.is_some_and(|c| l.u.derives_from(c, base));
        let comparator = match js && derives(l, lc, eq.number) {
            false => Comparator::Objects,
            true if derives(l, rc, eq.number) => Comparator::NumNum,
            true if derives(l, rc, eq.character) => Comparator::NumChar,
            true => Comparator::NumObject,
        };
        return Ok(EqEq::Boxes(comparator));
    }

    Ok(if js {
        match lc == Some(l.u.defn().string) {
            true => EqEq::SameString,
            false => EqEq::NullSafeEquals,
        }
    } else if is_null(l, left) {
        EqEq::IsNull(right)
    } else if is_null(l, right) {
        EqEq::IsNull(left)
    } else if is_non_null(l, left) {
        EqEq::Equals
    } else {
        EqEq::NullSafeEquals
    })
}

/// Whether both sides may be boxed values and are not of the same final class; on Scala.js, also
/// if they are of `java.lang.Float` or `Double`.
fn must_use_any_comparator(
    l: &mut Lower,
    (left, lc): (TNodeId, Option<SymbolId>),
    (right, rc): (TNodeId, Option<SymbolId>),
    js: bool,
) -> bool {
    if !(is_maybe_boxed(l, lc) && is_maybe_boxed(l, rc)) {
        return false;
    }
    let same_type = lc == rc && singleton(l, left) == singleton(l, right);
    let same_finals = same_type && lc.is_some_and(|c| l.u.symbol(c).flags.has(FINAL));
    !same_finals || (js && lc.is_some_and(|c| BOXED_FLOATS.contains(&l.u.binary_name(c).as_str())))
}

/// The boxed classes whose `equals` differ from `==` for `NaN` and `-0.0`.
const BOXED_FLOATS: [&str; 2] = ["java.lang.Float", "java.lang.Double"];

/// Whether class `c` is `Object`, `Serializable` or `Comparable`, or derives from `Number`,
/// `Character` or `Boolean` (dotty's `isMaybeBoxed`).
fn is_maybe_boxed(l: &mut Lower, c: Option<SymbolId>) -> bool {
    let (Ok(eq), Some(c)) = (l.equality(), c) else { return false };
    let bases = [eq.number, eq.character, eq.boolean];
    c == l.u.defn().object
        || [eq.serializable, eq.comparable].contains(&c)
        || bases.into_iter().any(|base| l.u.derives_from(c, base))
}

/// Determines the class `t` erases to: the class of its widened type if that is the erasure, else
/// the class of the erased binary name; of the underlying value for a value class's value.
pub fn erased_class(l: &mut Lower, t: TNodeId) -> Option<SymbolId> {
    let Erased::Class(name) = crate::erased_type(l, t).full() else { return None };
    let tpe = l.u.widen(l.tpd.tpe(t));
    if let Some(c) = l.u.class_symbol(tpe).filter(|&c| l.u.binary_name(c) == name) {
        return Some(c);
    }
    if let Some(c) = l.u.class_of_binary_name(&name) {
        return Some(c);
    }
    let tpe = l.u.class_ref(&name);
    l.u.class_symbol(tpe)
}

/// Determines `t`'s singleton type after dotty's erasure: if it refers to `this`, a local value,
/// an object or a value of a class.
fn singleton(l: &mut Lower, t: TNodeId) -> Option<TypeId> {
    let tpe = l.tpd.tpe(t);
    let singleton = match *l.u.ty(tpe) {
        tasty::Type::This(_) => true,
        tasty::Type::Sym(_, s) if !l.u.is_type_symbol(s) => {
            let in_class = l.u.symbol(s).owner.is_some_and(|o| l.u.is_class(o));
            !in_class || l.u.symbol(s).kind == tasty::Kind::Val || l.u.is_module(s)
        }
        _ => false,
    };
    singleton.then_some(tpe)
}

/// Determines the class `Long`, `Double` or `Float` and the boxed value if `t` boxes a value of
/// that class, not of an alias of it, which `##` hashes with `Statics.longHash`, `doubleHash` or
/// `floatHash` (dotty's `InterceptedMethods.poundPoundValue`, on `typeSymbol`).
pub fn boxed_hashed(l: &mut Lower, t: TNodeId) -> Option<(&'static PrimitiveClass, TNodeId)> {
    let Tree::Apply { fun, args } = *l.tpd.tree(t) else { return None };
    let &[value] = l.tpd.items(args) else { return None };
    let fun = l.tpd.sym(fun)?;
    let hashed = [&PrimitiveClass::LONG, &PrimitiveClass::DOUBLE, &PrimitiveClass::FLOAT];
    let primitive = hashed.into_iter().map(|p| l.primitive(p)).find(|p| p.box_method == fun)?;
    let tpe = l.u.widen(l.tpd.tpe(value));
    let class = l.u.class_symbol(tpe).filter(|_| l.u.dealias(tpe) == tpe)?;
    (class == primitive.class).then_some((primitive.entry, value))
}

/// Tells whether `t` is the literal `null`.
pub fn is_null(l: &Lower, t: TNodeId) -> bool {
    matches!(l.tpd.tree(t), Tree::Literal { value: Constant::Null })
}

/// Whether `t` is a literal or refers to an object (dotty's `isNonNullExpr`).
fn is_non_null(l: &Lower, t: TNodeId) -> bool {
    matches!(l.tpd.tree(t), Tree::Literal { .. } | Tree::ClassLiteral { .. })
        || l.tpd.sym(l.tpd.meth_part(t)).is_some_and(|s| l.u.is_module(s))
}
