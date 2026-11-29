// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/VarHandleInterop.scala
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/PostInlineNativeInterop.scala
//! The `VarHandle`s of fields on Scala Native (nscplugin's `VarHandleInterop`): a lookup of a
//! field becomes a handle of a binding of the field's address, an access a typed call of the handle.

mod access;
mod adapted;
mod binding;
mod field_updaters;
mod lookup;
mod modes;
mod proven;
mod trees;
mod typed;

use super::walk::children;
use crate::definitions::{FieldUpdaters, NativeVarHandles};
use crate::{Backend, Lower, Result};
use rustc_hash::{FxHashMap, FxHashSet};
use std::ops::ControlFlow;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree, Walk, traverse_up};

/// The names of the lookups the rewrite replaces.
const LOOKUPS: [&str; 2] = ["findVarHandle", "findStaticVarHandle"];

/// The name of the class whose access methods the rewrite replaces.
const VAR_HANDLE: &str = "VarHandle";

/// Rewrites the `VarHandle` lookups and accesses in `root`, owned by `unit_owner`, on Scala Native,
/// each after its arguments (nscplugin's `PostInlineNativeInterop.transformApply`).
///
/// - `lookup.findVarHandle(classOf[C], "f", classOf[T])` with `lookup` a `MethodHandles.lookup()`
///   or a `MethodHandles.privateLookupIn(classOf[D], MethodHandles.lookup())`: a handle of the
///   address of field `f` (`lookup::rewrite`).
/// - `h.getAndAdd(c, 1L)` and the other access modes of a `VarHandle` `h`: the typed access of the
///   field's kind if the operands' types are the field's, else the boxed one (`access::rewrite`).
///
/// A call statement's result is discarded (`prepareForBlock`'s `discardVarHandleResult`).
/// Reports nscplugin's errors for lookups it cannot prove; refuses `findStaticVarHandle`.
pub fn transform(l: &mut Lower, root: TNodeId, unit_owner: SymbolId) -> Result<()> {
    if l.backend != Backend::Native {
        return Ok(());
    }
    let (handles, updaters) = mentioned(l, root);
    let defs = Interop {
        handles: if handles { Some(l.native_var_handles()?) } else { None },
        updaters: if updaters { Some(l.field_updaters()?) } else { None },
    };
    if !handles && !updaters {
        return Ok(());
    }
    let discarded = l.tpd.fold(FxHashSet::default(), root, &mut |mut marked, t| {
        if let (Tree::Block { stats, .. }, Some(h)) = (l.tpd.tree(t), &defs.handles) {
            for &s in l.tpd.items(*stats) {
                mark_discarded(l, h, s, &mut marked);
            }
        }
        marked
    });
    let parents = l.tpd.fold(FxHashMap::default(), root, &mut |mut parents, p| {
        for c in children(l.tpd, p) {
            if callee(l, c).is_some_and(|m| {
                defs.handles.is_some_and(|h| proven::same_method(l, m, h.find_var_handle))
                    || field_updaters::factory(l, m).is_some()
            }) {
                parents.insert(c, p);
            }
        }
        parents
    });
    let mut failed = None;
    traverse_up(l, root, unit_owner, &mut |_, _, _| Walk::Children, &mut |l, t, owner| match rewrite(
        l,
        &defs,
        (t, parents.get(&t).copied()),
        owner,
        discarded.contains(&t),
    ) {
        Ok(()) => ControlFlow::Continue(()),
        Err(e) => {
            failed = Some(e);
            ControlFlow::Break(())
        }
    });
    failed.map_or(Ok(()), Err)
}

/// The definitions of what the unit calls: of `VarHandle`s, of atomic field updaters.
struct Interop {
    handles: Option<NativeVarHandles>,
    updaters: Option<FieldUpdaters>,
}

/// Whether a call in `root` may be a lookup or access, by its method's name or class's name, and
/// whether one is an updater factory.
fn mentioned(l: &Lower, root: TNodeId) -> (bool, bool) {
    l.tpd.fold((false, false), root, &mut |(handles, updaters), t| {
        let Some(m) = callee(l, t) else { return (handles, updaters) };
        let s = l.u.symbol(m);
        let handle =
            LOOKUPS.contains(&s.name.as_str()) || s.owner.is_some_and(|o| l.u.symbol(o).name == VAR_HANDLE);
        (handles || handle, updaters || field_updaters::factory(l, m).is_some())
    })
}

/// The method call `t` applies, if a call, under type arguments.
fn callee(l: &Lower, t: TNodeId) -> Option<SymbolId> {
    let Tree::Apply { mut fun, .. } = *l.tpd.tree(t) else { return None };
    while let Tree::TypeApply { fun: f, .. } = *l.tpd.tree(fun) {
        fun = f;
    }
    l.tpd.sym(fun)
}

/// Whether `m` is a method of `VarHandle`.
fn is_access(l: &Lower, defs: &NativeVarHandles, m: SymbolId) -> bool {
    l.u.symbol(m).owner == Some(defs.var_handle)
}

/// Marks the accesses whose results statement `t` discards (nscplugin's `discardVarHandleResult`).
fn mark_discarded(l: &Lower, defs: &NativeVarHandles, t: TNodeId, marked: &mut FxHashSet<TNodeId>) {
    match l.tpd.tree(t) {
        Tree::Apply { .. } if callee(l, t).is_some_and(|m| is_access(l, defs, m)) => {
            marked.insert(t);
        }
        &Tree::Block { expr, .. } => mark_discarded(l, defs, expr, marked),
        &Tree::If { thenp, elsep, .. } => {
            mark_discarded(l, defs, thenp, marked);
            mark_discarded(l, defs, elsep, marked);
        }
        &Tree::Match { cases, .. } => mark_cases(l, defs, l.tpd.items(cases), marked),
        &Tree::Try { expr, cases, .. } => {
            mark_discarded(l, defs, expr, marked);
            mark_cases(l, defs, l.tpd.items(cases), marked);
        }
        &Tree::Inlined { expansion, .. } => mark_discarded(l, defs, expansion, marked),
        &Tree::Typed { expr, tpt } if trees::is_unit(l, l.tpd.tpe(tpt)) => {
            mark_discarded(l, defs, expr, marked)
        }
        _ => {}
    }
}

fn mark_cases(l: &Lower, defs: &NativeVarHandles, cases: &[TNodeId], marked: &mut FxHashSet<TNodeId>) {
    for &c in cases {
        if let Tree::CaseDef { body, .. } = *l.tpd.tree(c) {
            mark_discarded(l, defs, body, marked);
        }
    }
}

/// Replaces call `t` of parent `parent`, owned by `owner`, by its rewrite if it is a lookup or an
/// access; a lookup's handle positioned as the parent's copy positions a new child.
fn rewrite(
    l: &mut Lower,
    defs: &Interop,
    (t, parent): (TNodeId, Option<TNodeId>),
    owner: SymbolId,
    discarded: bool,
) -> Result<()> {
    let Tree::Apply { args, .. } = *l.tpd.tree(t) else { return Ok(()) };
    let Some(m) = callee(l, t) else { return Ok(()) };
    let args = l.tpd.items(args).to_vec();
    let start = |l: &mut Lower| parent.map_or(l.tpd.span(t).start_pos(), |p| l.copied_child_start(p, t));
    let rewritten = match (&defs.handles, &defs.updaters, field_updaters::factory(l, m)) {
        (_, Some(u), Some((_, primitive))) => {
            let updater = field_updaters::rewrite(l, u, (t, owner), &args, primitive)?;
            let start = start(l);
            updater.map(|u| l.positioned_from(u, start))
        }
        (Some(h), ..) if proven::same_method(l, m, h.find_var_handle) => {
            let handle = lookup::rewrite(l, h, (t, owner), &args)?;
            let start = start(l);
            handle.map(|h| l.positioned_from(h, start))
        }
        (Some(h), ..) if proven::same_method(l, m, h.find_static_var_handle) => {
            return crate::unsupported(l.tpd.span(t), "static `VarHandle` lookups");
        }
        (Some(h), ..) if is_access(l, h, m) => access::rewrite(l, h, (t, owner), (m, &args), discarded)?,
        _ => None,
    };
    if let Some(new) = rewritten {
        l.copy_node(t, new);
    }
    Ok(())
}
