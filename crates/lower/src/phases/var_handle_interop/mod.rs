// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/VarHandleInterop.scala
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/PostInlineNativeInterop.scala
//! The `VarHandle`s of fields on Scala Native (nscplugin's `VarHandleInterop`): a lookup of a
//! field becomes a handle of a binding of the field's address, an access a typed call of the handle.

mod access;
mod adapted;
mod binding;
mod lookup;
mod modes;
mod proven;
mod trees;
mod typed;

use super::walk::children;
use crate::definitions::NativeVarHandles;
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
    if l.backend != Backend::Native || !mentions_var_handles(l, root) {
        return Ok(());
    }
    let defs = l.native_var_handles()?;
    let discarded = l.tpd.fold(FxHashSet::default(), root, &mut |mut marked, t| {
        if let Tree::Block { stats, .. } = *l.tpd.tree(t) {
            for &s in l.tpd.items(stats) {
                mark_discarded(l, &defs, s, &mut marked);
            }
        }
        marked
    });
    let parents = l.tpd.fold(FxHashMap::default(), root, &mut |mut parents, p| {
        for c in children(l.tpd, p) {
            if callee(l, c).is_some_and(|m| proven::same_method(l, m, defs.find_var_handle)) {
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

/// Whether a call in `root` may be a lookup or access, by its method's name or class's name.
fn mentions_var_handles(l: &Lower, root: TNodeId) -> bool {
    l.tpd.fold(false, root, &mut |found, t| {
        found
            || callee(l, t).is_some_and(|m| {
                let s = l.u.symbol(m);
                LOOKUPS.contains(&s.name.as_str())
                    || s.owner.is_some_and(|o| l.u.symbol(o).name == VAR_HANDLE)
            })
    })
}

/// The method call `t` applies, if a call.
fn callee(l: &Lower, t: TNodeId) -> Option<SymbolId> {
    let Tree::Apply { fun, .. } = *l.tpd.tree(t) else { return None };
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
    defs: &NativeVarHandles,
    (t, parent): (TNodeId, Option<TNodeId>),
    owner: SymbolId,
    discarded: bool,
) -> Result<()> {
    let Tree::Apply { args, .. } = *l.tpd.tree(t) else { return Ok(()) };
    let Some(m) = callee(l, t) else { return Ok(()) };
    let args = l.tpd.items(args).to_vec();
    let rewritten = if proven::same_method(l, m, defs.find_var_handle) {
        let handle = lookup::rewrite(l, defs, (t, owner), &args)?;
        let start = parent.map_or(l.tpd.span(t).start_pos(), |p| l.copied_child_start(p, t));
        handle.map(|h| l.positioned_from(h, start))
    } else if proven::same_method(l, m, defs.find_static_var_handle) {
        return crate::unsupported(l.tpd.span(t), "static `VarHandle` lookups");
    } else if is_access(l, defs, m) {
        access::rewrite(l, defs, (t, owner), (m, &args), discarded)?
    } else {
        None
    };
    if let Some(new) = rewritten {
        l.copy_node(t, new);
    }
    Ok(())
}
