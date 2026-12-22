// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LazyVals.scala
//   compiler/src/dotty/tools/dotc/transform/Mixin.scala
//! The lazy values and objects a class gets from its traits (dotty's `traitInits`, 4.2.1 and
//! 4.2.2), each made a lazy value of the class, its members named as `LazyVals` names them on
//! leaving the class; and the split of a lazy value, object or non-private method of a local trait
//! that uses local values into a deferred member and a method computing it.

use super::accessor_names::accessor_name;
use super::adapt::boxed_unit;
use super::explicit_outer::enclosing_instance;
use super::lazy_vals::{define_members, name_members};
use super::lift_names::fresh;
use super::mixin::{has_body, mixins};
use super::mixin_forwarders::forwarded;
use super::outer_args::declare_library;
use super::trait_fields::{forwarder, implemented_by};
use super::walk::subtrees;
use crate::definitions::symbol;
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use names::{name_kinds, nme};
use syntax::ast::Span;
use tasty::tags::{FIELDaccessor, FINAL, LAZY, SYNTHETIC};
use tasty::{Erased, Flags, Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// The suffix that the fresh name of the method computing a lazy value, object or non-private
/// method of a local trait that uses local values starts with.
const CAPTURING: &str = "$capturing";

/// Whether class `class` gets a lazy value for member `getter` of a trait of the unit.
pub fn is_mixed_in_lazy(l: &mut Lower, class: SymbolId, getter: SymbolId) -> bool {
    if l.u.symbol(getter).tree.is_some() {
        return false;
    }
    l.u.is_module(getter) || has(l.u, getter, LAZY) && has_body(l, getter) && implemented_by(l, class, getter)
}

/// Finds the lazy values and objects of trait `mixin` that `class` gets a lazy value for.
fn mixed_in_lazies(l: &mut Lower, class: SymbolId, mixin: SymbolId) -> Vec<SymbolId> {
    let decls = l.u.decls(mixin).unwrap_or_default();
    decls.into_iter().filter(|&getter| is_mixed_in_lazy(l, class, getter)).collect()
}

/// Finds the members of trait `mixin` that `class` gets members calling: lazy values, objects, then
/// methods.
pub fn needed_members(l: &mut Lower, class: SymbolId, mixin: SymbolId) -> Vec<SymbolId> {
    let mut members = mixed_in_lazies(l, class, mixin);
    members.extend(forwarded(l, class, mixin));
    members
}

/// Names the fields and `$lzyINIT` methods of the lazy values class `class` gets from its traits.
pub fn name_mixed_in(l: &mut Lower, class: SymbolId) {
    for mixin in mixins(l, class) {
        for getter in mixed_in_lazies(l, class, mixin) {
            let name = accessor_name(l, getter);
            let field = l.fresh_name(class, &name_kinds::lazy_local(&name));
            let init = l.fresh_name(class, &name_kinds::lazy_local_init(&name));
            l.lazies.mixed_in_names.insert((class, getter), (field, init));
        }
    }
}

/// Tells whether object `getter` of a trait is a JS object on Scala.js, which classes get as
/// `lazy val x = super[T].x` (dotty's `Mixin.traitInits`), not as a `new` of their own.
pub fn is_js_object(l: &mut Lower, getter: SymbolId) -> bool {
    let Some(class) = l.u.module_class(getter).filter(|_| l.backend == crate::Backend::Js) else {
        return false;
    };
    l.u.linearization(class).into_iter().any(|b| l.is_known(b, crate::Known::JsAny))
}

/// The lazy object `x = new T$x$(this)` of class `class` for object `getter` of a trait.
pub fn module_forwarder(l: &mut Lower, class: SymbolId, getter: SymbolId, span: Span) -> Result<TNodeId> {
    let module_class = l.u.module_class(getter);
    let ctor = module_class.and_then(|c| l.u.decls_named(c, nme::CONSTRUCTOR).into_iter().next());
    let (Some(module_class), Some(ctor)) = (module_class, ctor) else {
        return unsupported(span, "objects in traits without their class");
    };
    if (l.u.symbol(module_class).tree.is_some() || l.u.is_scala2(module_class))
        && let Some(outer) = enclosing_instance(l, module_class)
    {
        declare_library(l, module_class, ctor, outer);
    }
    let new = l.new_(module_class, Span::NONE);
    let this = l.this(class, Span::NONE);
    let rhs = l.call(new, ctor, &[this]);
    l.tpd.get_mut(rhs).tpe = l.tpd.get(new).tpe;
    let def = forwarder(l, class, getter, Some(rhs));
    let sym = l.tpd.sym(def).expect("a forwarder's symbol");
    let flags = l.u.symbol(sym).flags.with(LAZY).with(FIELDaccessor);
    l.u.set_flags(sym, flags);
    l.coords.insert(sym, Span::NONE);
    define(l, class, getter, sym, rhs);
    Ok(def)
}

/// The lazy value `lazy val x = super[M].x` of class `class` for lazy value `getter` of trait
/// `mixin`, the call at `at`; `BoxedUnit.UNIT` after the call of a `Unit` method `split` made.
pub fn lazy_forwarder(
    l: &mut Lower,
    class: SymbolId,
    mixin: SymbolId,
    getter: SymbolId,
    at: Span,
) -> Result<TNodeId> {
    let body = l.lifted.trait_bodies.get(&getter).copied().unwrap_or(getter);
    let args = super::local_traits::field_args(l, class, body, at)?;
    let sup = l.super_mix(class, mixin, at);
    let fun = l.select(sup, body, at);
    let info = l.u.info(getter);
    let result = l.u.result_type(info);
    let call = l.apply(fun, &args, result, at);
    let rhs = match body != getter && l.u.erase(result) == Erased::Unit {
        true => boxed_unit(l, call),
        false => call,
    };

    let def = forwarder(l, class, getter, Some(rhs));
    if let Tree::DefDef { tpt, .. } = *l.tpd.tree(def) {
        l.tpd.get_mut(tpt).span = at;
    }
    let sym = l.tpd.sym(def).expect("a forwarder's symbol");
    let flags = l.u.symbol(sym).flags.with(LAZY);
    l.u.set_flags(sym, flags);
    define(l, class, getter, sym, rhs);
    Ok(def)
}

/// Moves the parameters and right-hand side of lazy value, object or method `member`, defined by
/// `stat` in local trait definition `td`, into a method `m$capturing$N` of a fresh name after it,
/// leaving `member` deferred with parameters of its own; the method's definition and symbol.
pub fn split(l: &mut Lower, td: TNodeId, stat: TNodeId, member: SymbolId) -> (TNodeId, SymbolId) {
    let trait_ = l.tpd.sym(td).expect("a trait's symbol");
    let Tree::DefDef { paramss, tpt, rhs, .. } = *l.tpd.tree(stat) else { unreachable!("a method") };
    let body_name = fresh(l, trait_, &format!("{}{CAPTURING}", l.u.symbol(member).name));
    let flags = Flags::default().with(SYNTHETIC);
    let flags = if has(l.u, member, FINAL) { flags.with(FINAL) } else { flags };
    let body = l.u.define(symbol(&body_name, Kind::Def, trait_, flags));
    let info = l.u.info(member);
    l.u.set_info(body, info);
    for s in subtrees(l.tpd, stat) {
        if let Some(sym) = l.tpd.sym(s).filter(|&sym| l.u.symbol(sym).owner == Some(member)) {
            l.u.set_owner(sym, body);
        }
    }

    let (span, tpe) = (l.tpd.span(stat), l.tpd.tpe(tpt));
    let body_tpt = l.type_tree(tpe, l.tpd.span(tpt));
    let clauses: Vec<Vec<TNodeId>> =
        l.tpd.clause_items(paramss).iter().map(|&c| l.tpd.items(c).to_vec()).collect();
    let clauses: Vec<&[TNodeId]> = clauses.iter().map(Vec::as_slice).collect();
    let def = l.build().def_def(body, &clauses, body_tpt, rhs, span);
    let deferred = l.deferred_def(member, span);
    let Tree::DefDef { paramss, .. } = *l.tpd.tree(deferred) else { unreachable!("a method") };
    let Tree::DefDef { name, .. } = *l.tpd.tree(stat) else { unreachable!("a method") };
    l.tpd.get_mut(stat).tree = Tree::DefDef { name, paramss, tpt, rhs: None };
    l.u.set_deferred(member, true);
    l.lifted.trait_bodies.insert(member, body);

    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    let Tree::Template { constr, parents, self_, body: stats } = *l.tpd.tree(template) else {
        unreachable!("a trait's template")
    };
    let mut stats = l.tpd.items(stats).to_vec();
    let at = stats.iter().position(|&s| s == stat).expect("a member of the trait");
    stats.insert(at + 1, def);
    let stats = l.tpd.list(&stats);
    l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body: stats };
    (def, body)
}

/// Defines the members of lazy value `sym` of `class` for `getter`, with the names reserved
/// for them.
fn define(l: &mut Lower, class: SymbolId, getter: SymbolId, sym: SymbolId, rhs: TNodeId) {
    define_members(l, class, sym, rhs);
    let Some((field, init)) = l.lazies.mixed_in_names.remove(&(class, getter)) else {
        name_members(l, sym);
        return;
    };
    let members = l.lazies.members[&sym];
    l.u.rename(members.field, &field);
    l.u.rename(members.init, &init);
}
