// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Getters.scala
//   compiler/src/dotty/tools/dotc/transform/Mixin.scala
//! The accessors dotty's `Getters` and `Mixin` give the values of a library trait beyond its
//! TASTy: each value a getter, a concrete `var` a setter, a concrete `val` a trait setter.

use super::accessor_names::{accessor_name, is_renamed, trait_setter_name};
use super::getters::is_const_final;
use crate::Lower;
use crate::definitions::symbol;
use crate::symbols::has;
use names::name_kinds;
use tasty::tags::{FIELDaccessor, LAZY, MUTABLE, PARAMsetter, PRIVATE};
use tasty::{Flags, Kind, SymbolId, TypeId};

/// Gives the values of library trait `trait_` their getters, the concrete ones their setters, its
/// parameters their accessors and its constructor no parameters, once.
pub fn prepare(l: &mut Lower, trait_: SymbolId) {
    for value in l.u.decls(trait_).unwrap_or_default() {
        if l.u.symbol(value).kind == Kind::Param {
            param_accessor(l, value);
            continue;
        }
        if l.u.is_constructor(value) {
            strip_params(l, value);
            continue;
        }
        if l.u.symbol(value).kind != Kind::Val || has(l.u, value, FIELDaccessor) || l.u.is_module(value) {
            continue;
        }
        if l.u.body(value).is_none() {
            let flags = l.u.symbol(value).flags.with(FIELDaccessor);
            l.u.set_lowered_kind(value, Kind::Val, flags);
            continue;
        }
        if is_const_final(l, value) {
            if has(l.u, value, PRIVATE) {
                super::accessor_names::ensure_not_private(l, value);
            }
            continue;
        }
        let flags = l.u.symbol(value).flags.with(FIELDaccessor);
        l.u.set_lowered_kind(value, Kind::Val, flags);
        let info = l.u.info(value);
        if has(l.u, value, MUTABLE) {
            let setter = format!("{}_=", l.u.symbol(value).name);
            if l.u.decl(trait_, &setter).is_ok_and(|d| d.is_empty()) {
                define_setter(l, trait_, &setter, info);
            }
        }
        let trait_setter = !has(l.u, value, MUTABLE) || is_renamed(l, value);
        if trait_setter && !has(l.u, value, LAZY) {
            let setter = trait_setter_name(l, trait_, &accessor_name(l, value));
            define_setter(l, trait_, &setter, info);
        }
    }
}

/// Makes parameter `param` of a library trait the getter of its value, as `Getters` makes a
/// trait's own (dotty's `ParamAccessor` of `normalizeFlags`).
fn param_accessor(l: &mut Lower, param: SymbolId) {
    let flags = l.u.symbol(param).flags.with(PARAMsetter).with(FIELDaccessor);
    l.u.set_lowered_kind(param, Kind::Val, flags);
}

/// Makes constructor `init` of a library trait take no parameters if it takes some (dotty's
/// `Mixin.transformSym`).
fn strip_params(l: &mut Lower, init: SymbolId) {
    let info = l.u.info(init);
    let info = l.u.poly(info).map_or(info, |p| p.result);
    if l.u.method(info).is_none_or(|m| m.params.is_empty() && l.u.method(m.result).is_none()) {
        return;
    }
    let unit = l.u.class_ref(tasty::defn::UNIT);
    let binder = l.u.fresh_binder();
    let info = l.u.intern_method(binder, &[], unit, false, false);
    l.u.set_lowered_info(init, info);
}

/// Gives each concrete `val` of Scala 2 trait `trait_` of a jar its trait setter, once (dotty's
/// `Mixin.transformSym` with `needsTraitSetter`): a pickle has getters, not trait setters.
pub fn prepare_scala2(l: &mut Lower, trait_: SymbolId) {
    for getter in l.u.decls(trait_).unwrap_or_default() {
        let stable = l.u.symbol(getter).kind == Kind::Val
            && has(l.u, getter, FIELDaccessor)
            && !has(l.u, getter, MUTABLE)
            && !has(l.u, getter, LAZY)
            && !l.u.is_deferred(getter);
        if !stable || is_const_final(l, getter) {
            continue;
        }
        let setter = trait_setter_name(l, trait_, &accessor_name(l, getter));
        if l.u.decl(trait_, &setter).is_ok_and(|d| d.is_empty()) {
            let info = l.u.info(getter);
            define_setter(l, trait_, &setter, info);
        }
    }
}

/// Whether library trait `trait_` has a parameter (also one `prepare` made an accessor), an
/// object or a lazy value with an initializer, which a class mixing it in initializes.
pub fn has_class_inits(l: &mut Lower, trait_: SymbolId) -> bool {
    let decls = l.u.decls(trait_).unwrap_or_default();
    decls.into_iter().any(|v| match l.u.symbol(v).kind {
        Kind::Param => true,
        Kind::Val => {
            has(l.u, v, PARAMsetter) || l.u.is_module(v) || has(l.u, v, LAZY) && l.u.body(v).is_some()
        }
        _ => false,
    })
}

/// The deferred setter `name(x$0: value): Unit` of class `owner`.
pub fn define_setter(l: &mut Lower, owner: SymbolId, name: &str, value: TypeId) -> SymbolId {
    let setter = l.u.define(symbol(name, Kind::Def, owner, Flags::default().with(FIELDaccessor)));
    let unit = l.u.class_ref(tasty::defn::UNIT);
    let binder = l.u.fresh_binder();
    let params = [(l.u.intern_name(&name_kinds::synthetic_param(0)), value)];
    let info = l.u.intern_method(binder, &params, unit, false, false);
    l.u.set_info(setter, info);
    l.u.set_deferred(setter, true);
    setter
}
