// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LazyVals.scala
// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/AdaptLazyVals.scala
//! dotty's `LazyVals` (`transformMemberDefThreadSafeNew`, `transformStats`): each lazy value of a
//! class becomes a volatile field, an accessor reading it and a `$lzyINIT` method computing it under
//! compare-and-set of the field (through a `VarHandle` on the JVM, Scala Native's `LazyVals.objCAS`
//! otherwise); those `Mixin` adds come after the class's own. The `VarHandle`s come first in the
//! class body, after the fields of the values a local class captures.

mod accessor;
mod thread_unsafe;
mod var_handles;

use super::lazy_init::{init_method, native_cas};
use super::lazy_trees::object;
use crate::definitions::symbol;
use crate::symbols::has;
use crate::{Backend, Lower, Result, Unsupported};
use accessor::accessor_body;
use names::name_kinds;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use tasty::tags::{LAZY, MUTABLE, PRIVATE, SYNTHETIC};
use tasty::{Flags, Kind, SymbolId};
use typer::tpd::{Mark, TNodeId, Tree};
use var_handles::VarHandle;

/// The members `LazyVals` made for lazy values and local objects, and the names of those a class
/// gets from a trait.
#[derive(Default)]
pub struct LazyTables {
    /// The fields made for lazy values, in order.
    pub fields: Vec<LazyField>,
    /// The symbols of `fields`.
    pub thread_safe_fields: FxHashSet<SymbolId>,
    /// The `$lzyINIT` method and field of each class lazy value's accessor.
    pub members: FxHashMap<SymbolId, LazyMembers>,
    /// The accessor of each field of `members`.
    pub field_accessors: FxHashMap<SymbolId, SymbolId>,
    /// The accessors of local lazy values, before and after `LambdaLift`.
    pub local_accessors: FxHashSet<SymbolId>,
    /// The holders of local lazy values, variables in dotty's trees (`containerFlags`), each with
    /// its coordinate, the span of the value's definition.
    pub local_holders: FxHashMap<SymbolId, Span>,
    /// The accessor of each local object, by its value.
    pub local_objects: FxHashMap<SymbolId, SymbolId>,
    /// The accessor of each local lazy value or object, by its value and by its `$lzyINIT` method.
    pub locals: FxHashMap<SymbolId, SymbolId>,
    /// The names of the field and `$lzyINIT` method of each lazy value a class gets from a trait
    /// member, by class and member.
    pub mixed_in_names: FxHashMap<(SymbolId, SymbolId), (String, String)>,
}

/// A lazy value's field: its class, the field, its accessor and the accessor's definition span
/// before `LazyVals`.
pub struct LazyField {
    pub class: SymbolId,
    pub field: SymbolId,
    pub accessor: SymbolId,
    pub span: Span,
}

/// The lazy value being made: its class, accessor, field and `$lzyINIT` method.
pub struct Lazy {
    pub class: SymbolId,
    pub accessor: SymbolId,
    pub field: SymbolId,
    pub init: SymbolId,
    /// The fields set to `null` once the value is computed (dotty's `nullOut`).
    pub nulled: Vec<SymbolId>,
}

pub fn transform(
    l: &mut Lower,
    td: TNodeId,
    nullables: &mut FxHashMap<SymbolId, Vec<SymbolId>>,
) -> Result<()> {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(template) else { return Ok(()) };
    let mut stats = Vec::new();
    let mut mixed_in = Vec::new();
    let (mut handles, mut mixed_in_handles): (Vec<VarHandle>, Vec<VarHandle>) = (Vec::new(), Vec::new());
    for stat in l.tpd.items(body).to_vec() {
        let lazy = l.tpd.sym(stat).filter(|&s| has(l.u, s, LAZY));
        let (Tree::DefDef { name, paramss, tpt, rhs: Some(rhs) }, Some(accessor)) =
            (l.tpd.tree(stat).clone(), lazy)
        else {
            stats.push(stat);
            continue;
        };
        let span = l.tpd.span(stat);
        if l.u.is_trait(class) {
            stats.push(stat);
            continue;
        }
        if is_eager_module(l, accessor) {
            stats.extend(eager_module(l, accessor, stat, rhs));
            continue;
        }
        let field_span = match l.mixed_in.contains(&accessor) {
            true => Span::at(l.tpd.span(td).point()),
            false => span,
        };
        if thread_unsafe::is_thread_unsafe(l, accessor) {
            let lazy = define(l, class, accessor, nullables);
            stats.extend(thread_unsafe::members(l, &lazy, (stat, field_span), rhs)?);
            continue;
        }
        let defs = l.lazy_vals()?;
        let info = l.u.info(accessor);
        let lazy = define(l, class, accessor, nullables);
        let object = object(l);
        let field_tpt = l.type_tree(object, Span::NONE);
        stats.push(l.build().val_def(lazy.field, field_tpt, None, field_span));
        let handle = match l.backend {
            Backend::Jvm => {
                let found = var_handles::define(l, class, lazy.field, defs);
                Some(found.map_err(|e| Unsupported { at: span, ..e })?)
            }
            Backend::Native | Backend::NativeWithTasty | Backend::Js => None,
        };
        if let Some(handle) = handle {
            match l.mixed_in.contains(&accessor) {
                true => mixed_in_handles.insert(0, handle),
                false => handles.insert(0, handle),
            }
        }
        let static_select = l.tpd.has_mark(rhs, Mark::StaticSelect);
        let selected = l.getter_rhs.get(&accessor).copied().filter(|_| static_select);
        if let Some(r) = selected {
            l.tpd.get_mut(rhs).span = r;
        }
        let rhs_span = l.tpd.span(rhs);
        let at = if rhs_span.exists() { rhs_span.with_point(rhs_span.start()) } else { span };
        let body = accessor_body(l, &lazy, info, defs);
        let node = l.tpd.get_mut(stat);
        node.tree = Tree::DefDef { name, paramss, tpt, rhs: Some(body) };
        node.span = Span::NONE;
        stats.push(l.with_span(stat, at));
        let cas = match handle {
            Some(handle) => var_handles::compare_and_set(l, &lazy, handle.symbol)?,
            None => native_cas(l, &lazy)?,
        };
        let init = init_method(l, &lazy, (rhs, info), cas, defs);
        if selected.is_some() {
            reselect(l, init, rhs);
        }
        stats.push(init);
        l.lazies.thread_safe_fields.insert(lazy.field);
        let field = LazyField { class, field: lazy.field, accessor, span };
        match l.mixed_in.contains(&accessor) {
            true => mixed_in.push(field),
            false => l.lazies.fields.push(field),
        }
    }
    l.lazies.fields.extend(mixed_in);
    mixed_in_handles.extend(handles);
    var_handles::position(l, template, &mixed_in_handles);
    let inits: Vec<TNodeId> = mixed_in_handles.iter().map(|h| h.init).collect();
    let proxy = |s: &TNodeId| l.tpd.sym(*s).is_some_and(|f| l.lifted.proxies.iter().any(|p| p.field == f));
    let proxies = stats.iter().take_while(|s| proxy(s)).count();
    let mut members: Vec<TNodeId> = stats[..proxies].to_vec();
    members.extend(mixed_in_handles.iter().map(|h| h.def));
    members.extend(&stats[proxies..]);
    var_handles::initialize_first(l, class, &inits, &mut members);
    let body = l.tpd.list(&members);
    l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
    Ok(())
}

/// Gives static object reference `r` in `$lzyINIT` method `init` the span that copying its parent
/// gives it (`SelectStatic` after `LazyVals`).
fn reselect(l: &mut Lower, init: TNodeId, r: TNodeId) {
    let parent = super::walk::subtrees(l.tpd, init)
        .into_iter()
        .find(|&p| super::walk::children(l.tpd, p).contains(&r));
    if let Some(p) = parent {
        l.tpd.get_mut(r).span = Span::NONE;
        l.recopy(p);
    }
}

/// The `$lzyINIT` method and the field of a lazy value of a class, the field entered into the
/// class by `transform`.
#[derive(Clone, Copy)]
pub struct LazyMembers {
    pub init: SymbolId,
    pub field: SymbolId,
}

/// Defines the members of lazy value `accessor` of `class`, unnamed until `name_members`, and
/// makes the definitions in its right-hand side `rhs` owned by the `$lzyINIT` method, as
/// `LambdaLift` finds them in dotty.
pub fn define_members(l: &mut Lower, class: SymbolId, accessor: SymbolId, rhs: TNodeId) {
    let init = l.u.define(symbol("", Kind::Def, class, Flags::default().with(PRIVATE).with(SYNTHETIC)));
    let binder = l.u.fresh_binder();
    let object = object(l);
    let info = l.u.intern_method(binder, &[], object, false, false);
    l.u.set_info(init, info);
    let field = l.u.define(symbol("", Kind::Val, class, Flags::default().with(PRIVATE).with(MUTABLE)));
    l.u.unenter(field);
    l.u.set_info(field, object);
    l.lazies.members.insert(accessor, LazyMembers { init, field });
    l.lazies.field_accessors.insert(field, accessor);
    for s in super::walk::subtrees(l.tpd, rhs) {
        let defined =
            matches!(l.tpd.tree(s), Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. });
        if let Some(sym) = l.tpd.sym(s).filter(|&sym| defined && l.u.symbol(sym).owner == Some(accessor)) {
            l.u.set_owner(sym, init);
        }
    }
}

/// Names the field `x$lzyN` and the method `x$lzyINITN` of lazy value `accessor` of a class, in
/// that order, the field only for an eager object.
pub fn name_members(l: &mut Lower, accessor: SymbolId) {
    let name = l.u.symbol(accessor).name.clone();
    let members = l.lazies.members[&accessor];
    let field_name = l.fresh_name(accessor, &name_kinds::lazy_local(&name));
    l.u.rename(members.field, &field_name);
    if is_eager_module(l, accessor) || thread_unsafe::is_thread_unsafe(l, accessor) {
        return;
    }
    let init_name = l.fresh_name(accessor, &name_kinds::lazy_local_init(&name));
    l.u.rename(members.init, &init_name);
}

/// Whether `accessor` is the value of a synthetic object of a class that it does not take from a
/// trait, which dotty's `transformSyntheticModule` makes a field set in the constructor.
fn is_eager_module(l: &Lower, accessor: SymbolId) -> bool {
    let class = l.u.symbol(accessor).owner.filter(|&o| l.u.is_class(o) && !l.u.is_trait(o));
    class.is_some()
        && l.u.is_module(accessor)
        && has(l.u, accessor, SYNTHETIC)
        && !l.mixed_in.contains(&accessor)
}

/// Whether `field` holds an eager object.
pub fn is_eager_field(l: &Lower, field: SymbolId) -> bool {
    l.lazies.field_accessors.get(&field).is_some_and(|&accessor| is_eager_module(l, accessor))
}

/// The field `x$lzyN` of eager object `accessor` of definition `stat`, initialized with `rhs`,
/// and `stat` reading it.
fn eager_module(l: &mut Lower, accessor: SymbolId, stat: TNodeId, rhs: TNodeId) -> [TNodeId; 2] {
    let field = l.lazies.members[&accessor].field;
    let info = l.u.info(accessor);
    let tpe = l.u.result_type(info);
    l.u.set_info(field, tpe);
    l.u.set_flags(field, Flags::default().with(SYNTHETIC));
    l.u.enter(field);
    l.fields.insert(field, field);
    let at = match l.tpd.span(rhs) {
        r if r.exists() => r.end_pos(),
        _ => l.tpd.span(stat).start_pos(),
    };
    let tpt = l.type_tree(tpe, Span::NONE);
    let def = l.build().val_def(field, tpt, Some(rhs), Span::NONE);
    let read = l.field_ref(field, at);
    let Tree::DefDef { name, paramss, tpt, .. } = l.tpd.tree(stat).clone() else { unreachable!("a getter") };
    let node = l.tpd.get_mut(stat);
    (node.tree, node.span) = (Tree::DefDef { name, paramss, tpt, rhs: Some(read) }, at);
    [def, stat]
}

/// The lazy value `accessor` of `class` with its field entered, the fields of `nullables` it
/// nulls made mutable.
fn define(
    l: &mut Lower,
    class: SymbolId,
    accessor: SymbolId,
    nullables: &mut FxHashMap<SymbolId, Vec<SymbolId>>,
) -> Lazy {
    let LazyMembers { init, field } = l.lazies.members[&accessor];
    l.u.enter(field);
    l.fields.insert(field, field);
    let nulled = nullables.remove(&accessor).unwrap_or_default();
    for &f in &nulled {
        let flags = l.u.symbol(f).flags.with(MUTABLE);
        l.u.set_flags(f, flags);
    }
    Lazy { class, accessor, field, init, nulled }
}

/// `this.f = null` for each field `f` lazy value `lazy` nulls.
pub fn null_out(l: &mut Lower, lazy: &Lazy) -> Vec<TNodeId> {
    let unit = l.u.class_ref(tasty::defn::UNIT);
    let mut out = Vec::new();
    for &f in &lazy.nulled {
        let this = l.this(lazy.class, Span::NONE);
        let lhs = l.select(this, f, Span::NONE);
        let rhs = l.null_literal(Span::NONE);
        let t = l.tpd.node(Tree::Assign { lhs, rhs }, Span::NONE, Some(unit), None);
        out.push(l.positioned(t));
    }
    out
}
