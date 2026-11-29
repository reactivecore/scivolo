// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/VarHandleInterop.scala
//! An access of a field through a `VarHandle` (nscplugin's `rewriteVarHandleAccess`).

use super::modes::{AccessMode, access_mode};
use super::trees::{cast, class_of, kind, null, same_type, widened};
use super::typed::{TypedResult, typed_access, typed_result};
use crate::definitions::{NativeVarHandles, type_ref};
use crate::phases::lazy_trees;
use crate::{Lower, Result};
use syntax::ast::Span;
use tasty::{SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// An access being rewritten: its handle, coordinate and operands saved in local values, the type
/// of its variable, its own type widened, whether that is `Unit` and whether its result is discarded.
pub struct Access<'d> {
    pub defs: &'d NativeVarHandles,
    pub mode: AccessMode,
    pub receiver: SymbolId,
    pub saved_coordinate: SymbolId,
    pub operands: Vec<SymbolId>,
    pub variable: TypeId,
    pub result: TypeId,
    pub unit_result: bool,
    pub discarded: bool,
}

/// Rewrites call `app`, owned by `owner`, of access method `m` of `args` to
/// `{ val varHandleReceiver = h; val varHandleCoordinate = c; val varHandleOperand0 = v; ...;
/// h.validateInvocation(...); if (h.isExactVariableType(classOf[V])) typed else adapted }`, the
/// typed access alone without operands, the adapted one alone if the operands' or the result's
/// types are not the variable's; `None` for a method of no access mode.
///
/// Reports nscplugin's errors, `None`, for a call not of a selection and one of other arguments
/// than the coordinate and the mode's operands.
pub fn rewrite(
    l: &mut Lower,
    defs: &NativeVarHandles,
    (app, owner): (TNodeId, SymbolId),
    (m, args): (SymbolId, &[TNodeId]),
    discarded: bool,
) -> Result<Option<TNodeId>> {
    let name = l.u.symbol(m).name.clone();
    let Some(mode) = access_mode(&name) else { return Ok(None) };
    let span = l.tpd.span(app);
    let Tree::Apply { fun, .. } = *l.tpd.tree(app) else { return Ok(None) };
    let Tree::Select { qualifier, .. } = *l.tpd.tree(fun) else {
        l.report_error(span, format!("VarHandle.{name} has an unsupported call shape"));
        return Ok(None);
    };
    let n = mode.operation.operands;
    let (coordinate, operands) = match args.len() {
        k if k == n => (None, args),
        k if k == n + 1 => (Some(args[0]), &args[1..]),
        _ => {
            l.report_error(span, format!("VarHandle.{name} has an invalid coordinate/value arity"));
            return Ok(None);
        }
    };

    let mut stats = Vec::new();
    let receiver = save(l, owner, qualifier, "varHandleReceiver", &mut stats);
    let object = lazy_trees::object(l);
    let coordinate_tree = match coordinate {
        Some(c) => cast(l, c, object),
        None => null(l),
    };
    let saved_coordinate = save(l, owner, coordinate_tree, "varHandleCoordinate", &mut stats);
    let saved: Vec<SymbolId> = (operands.iter().enumerate())
        .map(|(i, &o)| save(l, owner, o, &format!("varHandleOperand{i}"), &mut stats))
        .collect();
    let app_tpe = l.tpd.tpe(app);
    let result = widened(l, app_tpe);
    let variable = match operands.first() {
        Some(&o) => widened(l, l.tpd.tpe(o)),
        None => result,
    };
    let unit_result = super::trees::is_unit(l, result);
    let discarded = discarded || unit_result;
    let a = Access {
        defs,
        mode,
        receiver,
        saved_coordinate,
        operands: saved,
        variable,
        result,
        unit_result,
        discarded,
    };

    let incompatible_operands = operands.iter().any(|&o| !same_type(l, l.tpd.tpe(o), variable));
    let typed = typed_result(l, &a);
    let incompatible_result = a.mode.operation.returns_value
        && !a.discarded
        && letter(l, a.result) != letter(l, a.variable)
        && typed == TypedResult::Same;
    let validation = super::adapted::validation(l, &a, (coordinate, operands))?;
    stats.push(validation);
    let expr = if incompatible_operands || incompatible_result {
        super::adapted::adapted(l, &a)?
    } else if operands.is_empty() {
        typed_access(l, &a, typed)?
    } else {
        let typed = typed_access(l, &a, typed)?;
        let adapted = super::adapted::adapted(l, &a)?;
        let variable = class_of(l, a.variable);
        let handle = a.handle(l);
        let exact = super::trees::call_named(l, handle, defs.native, "isExactVariableType", &[variable])?;
        let (then_tpe, else_tpe) = (l.tpd.tpe(typed), l.tpd.tpe(adapted));
        let tpe = if same_type(l, then_tpe, else_tpe) { then_tpe } else { app_tpe };
        lazy_trees::if_(l, exact, typed, adapted, tpe)
    };
    Ok(Some(lazy_trees::block(l, &stats, expr)))
}

impl Access<'_> {
    /// `varHandleReceiver.asInstanceOf[NativeVarHandle]`.
    pub fn handle(&self, l: &mut Lower) -> TNodeId {
        let r = local_ref(l, self.receiver);
        let native = type_ref(l.u, self.defs.native);
        cast(l, r, native)
    }

    pub fn coordinate_ref(&self, l: &mut Lower) -> TNodeId {
        local_ref(l, self.saved_coordinate)
    }

    /// The constants of the mode's bitwise operation, if any, and memory order.
    pub fn mode_args(&self, l: &mut Lower) -> Result<Vec<TNodeId>> {
        let mut args = Vec::new();
        if let Some(b) = self.mode.bitwise {
            args.push(super::trees::protocol_value(l, self.defs.bitwise_operation, b)?);
        }
        args.push(super::trees::protocol_value(l, self.defs.memory_order, self.mode.memory_order)?);
        Ok(args)
    }
}

/// Saves `tree` in a new local value `name` of `owner`, its definition added to `stats`.
fn save(l: &mut Lower, owner: SymbolId, tree: TNodeId, name: &str, stats: &mut Vec<TNodeId>) -> SymbolId {
    let tpe = widened(l, l.tpd.tpe(tree));
    let s = lazy_trees::local(l, owner, name, tpe, false);
    stats.push(lazy_trees::val_def(l, s, tree));
    s
}

pub fn local_ref(l: &mut Lower, s: SymbolId) -> TNodeId {
    let r = l.ident(s, Span::NONE);
    l.positioned(r)
}

/// The erased letter of the primitive of `t`, `None` for a reference.
pub fn letter(l: &mut Lower, t: TypeId) -> Option<char> {
    kind(l, t).map(|p| p.letter)
}

/// The method of `BoxesRunTime` boxing the primitive of letter `c`.
pub fn box_method(c: char) -> &'static str {
    match c {
        'z' => "boxToBoolean",
        'c' => "boxToCharacter",
        'b' => "boxToByte",
        's' => "boxToShort",
        'i' => "boxToInteger",
        'j' => "boxToLong",
        'f' => "boxToFloat",
        _ => "boxToDouble",
    }
}
