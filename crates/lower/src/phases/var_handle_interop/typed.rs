// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/VarHandleInterop.scala
//! The typed access through a `VarHandle` (nscplugin's `typedAccess` in `rewriteVarHandleAccess`).

use super::access::{Access, box_method, letter, local_ref};
use super::modes::GET;
use super::trees::{cast, class_of, discarding, kind};
use crate::definitions::{PRIMITIVES, boxed_class};
use crate::phases::lazy_trees;
use crate::{Lower, Result};
use syntax::ast::Span;
use tasty::TypeId;
use typer::tpd::TNodeId;

/// The byte, short, int, long, float and double letters, each widening to those after it.
const NUMERIC: [char; 6] = ['b', 's', 'i', 'j', 'f', 'd'];

/// What the typed access does with its call's result: keeps it, boxes it with `BoxesRunTime`'s
/// method or widens it with the primitive's method of that name.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TypedResult {
    Same,
    Boxed(&'static str),
    Widened(&'static str),
}

/// The boxing or widening the typed access gives its result (nscplugin's `resultBoxing` and
/// `resultWidening`).
pub fn typed_result(l: &mut Lower, a: &Access) -> TypedResult {
    if !a.mode.operation.returns_value || a.discarded {
        return TypedResult::Same;
    }
    let (from, to) = (letter(l, a.variable), letter(l, a.result));
    if let (Some(from), Some(to)) = (from, to) {
        let targets = match from {
            'c' => &NUMERIC[2..],
            _ => NUMERIC.iter().position(|&c| c == from).map_or(&[][..], |i| &NUMERIC[i + 1..]),
        };
        return match targets.contains(&to) {
            true => TypedResult::Widened(conversion(to)),
            false => TypedResult::Same,
        };
    }
    let Some(from) = from.filter(|_| to.is_none()) else { return TypedResult::Same };
    let boxed = l.u.class_ref(boxed_class(from).expect("a primitive's box"));
    match l.u.is_subtype(boxed, a.result) {
        true => TypedResult::Boxed(box_method(from)),
        false => TypedResult::Same,
    }
}

/// The typed access: `h.addLong(varHandleCoordinate, varHandleOperand0, Volatile)`, its result
/// discarded, boxed, widened or cast to the access's type.
pub fn typed_access(l: &mut Lower, a: &Access, typed: TypedResult) -> Result<TNodeId> {
    let reference = kind(l, a.variable).is_none();
    let object = lazy_trees::object(l);
    let mut args = vec![a.coordinate_ref(l)];
    for &o in &a.operands {
        let v = local_ref(l, o);
        args.push(if reference { cast(l, v, object) } else { v });
    }
    let boxed_read = a.mode.operation == GET && kind(l, a.result).is_none();
    if boxed_read {
        args.push(class_of(l, a.result));
    }
    args.extend(a.mode_args(l)?);
    let method = match boxed_read {
        true => "getBoxedReference".to_owned(),
        false => format!("{}{}", a.mode.operation.prefix, kind_name(l, a.variable)),
    };
    let handle = a.handle(l);
    let call = super::trees::call_named(l, handle, a.defs.native, &method, &args)?;
    Ok(match typed {
        _ if a.unit_result => discarding(l, call, false),
        _ if a.discarded && kind(l, a.result).is_none() => discarding(l, call, true),
        _ if reference => cast(l, call, a.result),
        TypedResult::Boxed(m) => {
            let boxed = super::trees::boxed(l, a.defs, m, call)?;
            cast(l, boxed, a.result)
        }
        TypedResult::Widened(m) => {
            let class = kind(l, a.variable).expect("a primitive variable").class;
            let m = lazy_trees::method(l, class, m, Span::NONE)?;
            let widened = l.select(call, m, Span::NONE);
            l.tpd.get_mut(widened).tpe = Some(a.result);
            l.positioned(widened)
        }
        TypedResult::Same => call,
    })
}

/// The name of the typed methods of `NativeVarHandle` for variables of type `t`.
fn kind_name(l: &mut Lower, t: TypeId) -> &'static str {
    let letter = letter(l, t);
    let name = PRIMITIVES.iter().find(|&&(_, c)| Some(c) == letter).map(|&(n, _)| n);
    name.unwrap_or("Reference")
}

/// The method of a primitive converting it to the primitive of letter `to`.
fn conversion(to: char) -> &'static str {
    match to {
        's' => "toShort",
        'i' => "toInt",
        'j' => "toLong",
        'f' => "toFloat",
        _ => "toDouble",
    }
}
