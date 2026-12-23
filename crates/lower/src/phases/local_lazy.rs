// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LazyVals.scala
//! dotty's `LazyVals.transformLocalDef`: a local lazy value becomes a `LazyRef` holder at the
//! start of its block, a synchronized `$lzyINIT` method and an accessor the references call.

use super::casts::class_named;
use super::lazy_trees::{call, dup, if_, method, method_def, method_symbol, object, val_def};
use super::lazy_value_classes::Held;
use super::walk::{children, subtrees};
use crate::definitions::{symbol, type_ref};
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use names::{name_kinds, nme};
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::tags::{INLINE, LAZY, SYNTHETIC};
use tasty::{Erased, Flags, Kind, SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// A local lazy value made methods: its holder's, its `$lzyINIT` method's and its accessor's
/// definitions, the value and its accessor.
struct Expanded {
    defs: [TNodeId; 3],
    value: SymbolId,
    accessor: SymbolId,
}

/// A holder: its symbol, its class and the type of its `value`.
struct Holder {
    sym: SymbolId,
    class: SymbolId,
    value: TypeId,
}

/// Makes the local lazy values of unit `root` methods and names the members of its classes' lazy
/// values, in one walk with inner trees first.
pub fn transform(l: &mut Lower, root: TNodeId) -> Result<()> {
    let mut expanded = FxHashMap::default();
    let mut todo = vec![(root, false)];
    while let Some((t, visited)) = todo.pop() {
        let lazy = l.tpd.sym(t).filter(|&s| has(l.u, s, LAZY) || l.u.is_module(s));
        let inline =
            matches!(l.tpd.tree(t), Tree::DefDef { .. }) && l.tpd.sym(t).is_some_and(|s| has(l.u, s, INLINE));
        if inline {
            continue;
        } else if !visited {
            todo.push((t, true));
            todo.extend(children(l.tpd, t).into_iter().rev().map(|c| (c, false)));
        } else if let (Tree::ValDef { .. }, Some(s)) = (l.tpd.tree(t), lazy)
            && l.u.symbol(s).owner.is_some_and(|o| super::local_free::is_term(l, o))
        {
            let e = expand(l, t)?;
            if l.u.is_module(s) {
                l.lazies.local_objects.insert(s, e.accessor);
            }
            expanded.insert(t, e);
        } else if let (Tree::DefDef { .. }, Some(s)) = (l.tpd.tree(t), lazy)
            && l.lazies.members.contains_key(&s)
        {
            super::lazy_vals::name_members(l, s);
        } else if let (Tree::TypeDef { .. }, Some(c)) = (l.tpd.tree(t), l.tpd.sym(t))
            && l.u.is_class(c)
            && !l.u.is_trait(c)
        {
            super::trait_lazies::name_mixed_in(l, c);
        } else if let Tree::Block { stats, expr } = *l.tpd.tree(t) {
            let items = l.tpd.items(stats).to_vec();
            if !items.iter().any(|s| expanded.contains_key(s)) {
                continue;
            }
            let (mut holders, mut others) = (Vec::new(), Vec::new());
            for s in items {
                match expanded.remove(&s) {
                    Some(e) => {
                        holders.push(e.defs[0]);
                        others.extend(&e.defs[1..]);
                        call_accessor(l, t, &e);
                    }
                    None => others.push(s),
                }
            }
            holders.extend(others);
            let stats = l.tpd.list(&holders);
            l.tpd.get_mut(t).tree = Tree::Block { stats, expr };
            l.recopy(t);
        }
    }
    Ok(())
}

/// The holder, `$lzyINIT` method and accessor of local lazy value definition `stat`.
fn expand(l: &mut Lower, stat: TNodeId) -> Result<Expanded> {
    let span = l.tpd.span(stat);
    let value = l.tpd.sym(stat).expect("a value definition's symbol");
    let Tree::ValDef { rhs: Some(rhs), .. } = *l.tpd.tree(stat) else { unreachable!("a lazy value") };
    let owner = l.u.symbol(value).owner.expect("a local value's owner");
    let name = l.u.symbol(value).name.clone();
    let declared = l.u.info(value);
    let held = Held::of(l, declared);
    let (rhs, mut info) = match &held {
        Some(h) => (h.unwrapped(l, rhs), h.stored),
        None => (rhs, declared),
    };
    if l.u.erase(info) == Erased::Unit {
        info = l.u.info(l.defs.boxed_unit_unit);
    }
    let result = if held.is_some() { declared } else { info };
    let holder = holder(l, owner, &name, info, span)?;
    let new = l.new_(holder.class, Span::NONE);
    let ctor = method(l, holder.class, nme::CONSTRUCTOR, span)?;
    let alloc = call(l, new, ctor, &[]);
    let holder_def = val_def(l, holder.sym, alloc);
    let holder_ref = l.ident(holder.sym, Span::NONE);
    let get_value = holder_call(l, &holder, holder_ref, nme::VALUE, &[], span)?;
    let get_value = l.with_span(get_value, span);
    let receiver = dup(l, holder_ref);
    let initialized = holder_call(l, &holder, receiver, "initialized", &[], span)?;
    l.tpd.get_mut(initialized).tpe = Some(l.u.class_ref(tasty::defn::BOOLEAN));
    let init_name = l.fresh_name(owner, &name_kinds::lazy_local_init(&name));
    let init = method_symbol(l, &init_name, owner, result);
    for s in subtrees(l.tpd, rhs) {
        if let Some(sym) = l.tpd.sym(s).filter(|&sym| l.u.symbol(sym).owner == Some(value)) {
            l.u.set_owner(sym, init);
        }
    }
    let receiver = dup(l, holder_ref);
    let rhs = conform(l, rhs, &holder, info);
    let initialize = holder_call(l, &holder, receiver, "initialize", &[rhs], span)?;
    let receiver = dup(l, holder_ref);
    let sync = l.select(receiver, l.defs.synchronized, Span::NONE);
    let sync = l.positioned(sync);
    let targ = l.type_tree(info, Span::NONE);
    let sync = l.build().type_apply(sync, &[targ], info, Span::NONE);
    let sync = l.positioned(sync);
    let cond = if_(l, initialized, get_value, initialize, holder.value);
    let body = conform(l, cond, &holder, info);
    let synced = l.apply(sync, &[body], info, Span::NONE);
    let mut synced = l.positioned(synced);
    if let Some(h) = &held {
        synced = h.wrapped(l, synced);
    }
    let init_def = method_def(l, init, result, synced);
    let accessor_name = l.u.symbol(value).run_name().to_owned();
    let accessor = method_symbol(l, &accessor_name, owner, result);
    l.lazies.local_accessors.insert(accessor);
    l.lazies.locals.extend([(value, accessor), (init, accessor)]);
    if let Some(&at) = l.inlined.at.get(&value) {
        l.inlined.at.extend([(init, at), (accessor, at)]);
    }
    let init_ref = l.ident(init, Span::NONE);
    let init_call = l.apply(init_ref, &[], result, Span::NONE);
    let mut init_call = l.positioned(init_call);
    if let Some(h) = &held {
        init_call = h.value_of(l, init_call);
    }
    let (initialized, get_value) = (dup(l, initialized), dup(l, get_value));
    let cond = if_(l, initialized, get_value, init_call, holder.value);
    let mut body = conform(l, cond, &holder, info);
    if let Some(h) = &held {
        body = h.wrapped(l, body);
    }
    let accessor_def = method_def(l, accessor, result, body);
    l.position_thicket(&[holder_def, init_def, accessor_def]);
    let holder_span = l.tpd.span(holder_def);
    if holder_span.exists() && span.exists() && l.backend != crate::Backend::Js {
        l.tpd.get_mut(holder_def).span = holder_span.with_point(span.point());
    }
    Ok(Expanded { defs: [holder_def, init_def, accessor_def], value, accessor })
}

/// The holder `name$lzyN` of `owner` for a lazy value of type `info` (dotty's `LazyHolder`).
fn holder(l: &mut Lower, owner: SymbolId, name: &str, info: TypeId, span: Span) -> Result<Holder> {
    let (class_name, value) = match l.u.erase(info) {
        Erased::Prim(p) => (format!("scala.runtime.Lazy{}", p.name), info),
        Erased::RawPtr | Erased::RawSize => return unsupported(span, "local lazy values of raw types"),
        _ => ("scala.runtime.LazyRef".to_owned(), object(l)),
    };
    let Some(class) = class_named(l, &class_name) else {
        return unsupported(span, format!("{class_name} missing"));
    };
    let holder_name = l.fresh_name(owner, &name_kinds::lazy_local(name));
    let sym = l.u.define(symbol(&holder_name, Kind::Val, owner, Flags::default().with(SYNTHETIC)));
    let tpe = type_ref(l.u, class);
    l.u.set_info(sym, tpe);
    l.lazies.local_holders.insert(sym, span);
    Ok(Holder { sym, class, value })
}

/// `receiver.m(args)` of the type of the holder's value.
fn holder_call(
    l: &mut Lower,
    holder: &Holder,
    receiver: TNodeId,
    m: &str,
    args: &[TNodeId],
    span: Span,
) -> Result<TNodeId> {
    let m = method(l, holder.class, m, span)?;
    let t = call(l, receiver, m, args);
    l.tpd.get_mut(t).tpe = Some(holder.value);
    Ok(t)
}

/// `t`, cast to `info` if the holder's value is a reference that `info` does not erase to
/// (dotty's `ensureConforms`).
fn conform(l: &mut Lower, t: TNodeId, holder: &Holder, info: TypeId) -> TNodeId {
    let erased_object = Erased::object();
    if holder.value != object(l) || l.u.erase(info) == erased_object {
        return t;
    }
    let fun = l.select(t, l.defs.as_instance_of, Span::NONE);
    let fun = l.positioned(fun);
    let tpt = l.type_tree(info, Span::NONE);
    let cast = l.build().type_apply(fun, &[tpt], info, Span::NONE);
    l.positioned(cast)
}

/// A call at `span` of the accessor of local object or lazy value `s`, if it is one.
pub fn object_call(l: &mut Lower, s: SymbolId, span: Span) -> Option<TNodeId> {
    let accessor = match l.lazies.local_objects.get(&s) {
        Some(&a) => a,
        None => *l.lazies.locals.get(&s)?,
    };
    let fun = l.ident(accessor, span);
    let info = l.u.info(accessor);
    let tpe = l.u.result_type(info);
    Some(l.apply(fun, &[], tpe, span))
}

/// Makes the references to the local lazy value of `e` in `block` calls of its accessor.
fn call_accessor(l: &mut Lower, block: TNodeId, e: &Expanded) {
    let info = l.u.info(e.accessor);
    let info = l.u.result_type(info);
    for t in super::explicit_outer::terms(l, block, true) {
        if matches!(l.tpd.tree(t), Tree::Ident { .. }) && l.tpd.sym(t) == Some(e.value) {
            let span = l.tpd.span(t);
            let fun = l.ident(e.accessor, span);
            let call = l.apply(fun, &[], info, span);
            l.copy_node(t, call);
        }
    }
}
