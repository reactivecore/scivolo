// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/VarHandleInterop.scala
//! The boxed access through a `VarHandle` and the validation before an access (nscplugin's
//! `adapted` and `validation` in `rewriteVarHandleAccess`).

use super::access::{Access, box_method, letter, local_ref};
use super::modes::NO_BITWISE;
use super::trees::{call_named, cast, class_of, class_of_or_unit, discarding, kind, null, protocol_value};
use crate::definitions::boxed_class;
use crate::phases::lazy_trees;
use crate::{Lower, Result};
use tasty::SymbolId;
use typer::tpd::TNodeId;

/// `h.invokeAdapted(Add, varHandleCoordinate, expected, value, classOf[E], classOf[V],
/// classOf[R], Volatile, Or)` of the boxed operands, its result discarded, cast or unboxed.
pub fn adapted(l: &mut Lower, a: &Access) -> Result<TNodeId> {
    let expected = (a.operands.len() == 2).then(|| a.operands[0]);
    let value = a.operands.last().copied();
    let operation = protocol_value(l, a.defs.access_operation, a.mode.operation.constant)?;
    let coordinate = a.coordinate_ref(l);
    let expected_value = boxed_operand(l, a, expected)?;
    let value_value = boxed_operand(l, a, value)?;
    let expected_type = operand_type(l, expected);
    let expected_type = class_of_or_unit(l, expected_type);
    let value_type = operand_type(l, value);
    let value_type = class_of_or_unit(l, value_type);
    let result_type = class_of_or_unit(l, (!a.discarded).then_some(a.result));
    let order = protocol_value(l, a.defs.memory_order, a.mode.memory_order)?;
    let bitwise = protocol_value(l, a.defs.bitwise_operation, a.mode.bitwise.unwrap_or(NO_BITWISE))?;
    let args = [
        operation,
        coordinate,
        expected_value,
        value_value,
        expected_type,
        value_type,
        result_type,
        order,
        bitwise,
    ];
    let handle = a.handle(l);
    let call = call_named(l, handle, a.defs.native, "invokeAdapted", &args)?;

    let result = kind(l, a.result);
    if a.unit_result {
        return Ok(discarding(l, call, false));
    }
    if a.discarded && result.is_none() {
        return Ok(discarding(l, call, true));
    }
    let Some(result) = result else { return Ok(cast(l, call, a.result)) };
    let wrapper = boxed_class(result.letter).expect("a primitive's box");
    let wrapper_type = l.u.class_ref(wrapper);
    let wrapper = l.u.class_symbol(wrapper_type).expect("a box class");
    let unboxed = cast(l, call, wrapper_type);
    call_named(l, unboxed, wrapper, unboxing_method(result.letter), &[])
}

/// `h.validateInvocation(Add, classOf[C], classOf[E], classOf[V], classOf[R])` of coordinate
/// `coordinate` and `operands` as written, `null` for no coordinate, `classOf[Unit]` for no
/// operand and a discarded result.
pub fn validation(
    l: &mut Lower,
    a: &Access,
    (coordinate, operands): (Option<TNodeId>, &[TNodeId]),
) -> Result<TNodeId> {
    let operation = protocol_value(l, a.defs.access_operation, a.mode.operation.constant)?;
    let coordinate = match coordinate {
        Some(c) => {
            let tpe = super::trees::widened(l, l.tpd.tpe(c));
            class_of(l, tpe)
        }
        None => null(l),
    };
    let expected = (operands.len() == 2).then(|| operands[0]);
    let expected = expected.map(|e| super::trees::widened(l, l.tpd.tpe(e)));
    let expected = class_of_or_unit(l, expected);
    let value = operands.last().map(|&v| super::trees::widened(l, l.tpd.tpe(v)));
    let value = class_of_or_unit(l, value);
    let discarded = a.mode.operation.returns_value && a.discarded;
    let result = class_of_or_unit(l, (!discarded).then_some(a.result));
    let handle = a.handle(l);
    call_named(
        l,
        handle,
        a.defs.native,
        "validateInvocation",
        &[operation, coordinate, expected, value, result],
    )
}

/// Saved operand `o` boxed: cast to `Object` if a reference, else through `BoxesRunTime`;
/// `null` for none.
fn boxed_operand(l: &mut Lower, a: &Access, o: Option<SymbolId>) -> Result<TNodeId> {
    let Some(o) = o else { return Ok(null(l)) };
    let v = local_ref(l, o);
    let tpe = l.u.info(o);
    match letter(l, tpe) {
        None => {
            let object = lazy_trees::object(l);
            Ok(cast(l, v, object))
        }
        Some(c) => super::trees::boxed(l, a.defs, box_method(c), v),
    }
}

/// The type of saved operand `o`, if any.
fn operand_type(l: &mut Lower, o: Option<SymbolId>) -> Option<tasty::TypeId> {
    o.map(|o| l.u.info(o))
}

/// The method of a box class giving the primitive of letter `c`.
fn unboxing_method(c: char) -> &'static str {
    match c {
        'z' => "booleanValue",
        'c' => "charValue",
        'b' => "byteValue",
        's' => "shortValue",
        'i' => "intValue",
        'j' => "longValue",
        'f' => "floatValue",
        _ => "doubleValue",
    }
}
