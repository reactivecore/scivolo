// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Mixin.scala
//   compiler/src/dotty/tools/dotc/transform/MixinOps.scala
//! The trait fields of dotty's `Mixin`: a trait's values become deferred getters, a `val` with a
//! trait setter `T$_setter_$x_=`; a class gets, for each trait it mixes in, a getter of each value
//! it does not override, the call of the trait's initializer `$init$` and its setters, which
//! `Memoize` makes store fields.

use super::accessor_names::{accessor_name, is_renamed, outside_name, trait_setter_name};
use super::function_classes::function_class_arity;
use super::getters::{is_abstract_var_setter, is_const_final, is_param_accessor, is_setter};
use super::library_traits::define_setter;
use super::mixin::has_body;
use super::overriding_pairs::matching;
use super::trait_lazies::{is_js_object, lazy_forwarder, module_forwarder};
use super::trait_params::TraitCall;
use crate::definitions::symbol;
use crate::symbols::has;
use crate::{Lower, Result};
use names::{name_kinds, nme};
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::tags::{FIELDaccessor, LAZY, MUTABLE, PARAMsetter, PRIVATE, SYNTHETIC};
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Template, Tree};

/// Whether `s` is a getter of a concrete value of a trait: a variable's or one with a trait setter.
fn is_trait_getter(l: &mut Lower, s: SymbolId) -> bool {
    if !has(l.u, s, FIELDaccessor) || is_setter(l, s) || has(l.u, s, LAZY) {
        return false;
    }
    let Some(trait_) = l.u.symbol(s).owner else { return false };
    let setter = match has(l.u, s, MUTABLE) {
        true => format!("{}_=", l.u.symbol(s).name),
        false => trait_setter_name(l, trait_, &accessor_name(l, s)),
    };
    l.u.decl(trait_, &setter).is_ok_and(|d| !d.is_empty())
}

/// Makes the getters and setters of trait definition `td` deferred, adding after each `val` its
/// trait setter, defined in the order of the trait's declarations (dotty's `traitDefs` and
/// `transformInfo`).
pub fn trait_defs(l: &mut Lower, td: TNodeId) -> Vec<TNodeId> {
    let trait_ = l.tpd.sym(td).expect("a trait definition's symbol");
    let mut out = Vec::new();
    let vals = vals_without_setters(l, td, trait_, &mut out);

    let decls = l.u.decls(trait_).unwrap_or_default();
    let mut in_decls = vals.clone();
    in_decls.sort_by_key(|&(_, g)| decls.iter().position(|&d| d == g).unwrap_or(usize::MAX));
    let mut setters = FxHashMap::default();
    for (_, getter) in in_decls {
        setters.insert(getter, trait_setter(l, trait_, getter, l.tpd.span(td)));
    }

    for &(at, getter) in vals.iter().rev() {
        out.insert(at, setters[&getter]);
    }
    out
}

/// Pushes the statements of trait definition `td` of trait `trait_` to `out`, its getters and
/// setters deferred, and lists each `val` without a setter with the index after it in `out`.
fn vals_without_setters(
    l: &mut Lower,
    td: TNodeId,
    trait_: SymbolId,
    out: &mut Vec<TNodeId>,
) -> Vec<(usize, SymbolId)> {
    let Template { body, .. } = l.tpd.class_template(td).expect("a trait definition");
    let mut vals = Vec::new();
    for stat in l.tpd.items(body).to_vec() {
        out.push(stat);
        let (Tree::DefDef { name, paramss, tpt, rhs }, Some(s)) = (l.tpd.tree(stat).clone(), l.tpd.sym(stat))
        else {
            continue;
        };
        if is_param_accessor(l, s) && !is_setter(l, s) {
            l.u.set_deferred(s, true);
            continue;
        }
        let abstract_getter = rhs.is_none() && !is_setter(l, s);
        let skip = !has(l.u, s, FIELDaccessor) || has(l.u, s, LAZY) || l.u.is_module(s);
        if skip || is_const_final(l, s) || abstract_getter {
            continue;
        }
        l.u.set_deferred(s, true);
        if is_setter(l, s) {
            l.tpd.get_mut(stat).tree = Tree::DefDef { name, paramss, tpt, rhs: None };
            continue;
        }
        let getter_name = l.u.symbol(s).name.clone();
        let setters = l.u.decls_named(trait_, &format!("{getter_name}_="));
        let has_setter = setters.into_iter().any(|s| is_setter(l, s));
        if !has_setter || is_renamed(l, s) {
            vals.push((out.len(), s));
        }
    }
    vals
}

/// The deferred trait setter `T$_setter_$x_=(x$0: X): Unit` of getter `getter` of trait `trait_`.
fn trait_setter(l: &mut Lower, trait_: SymbolId, getter: SymbolId, span: Span) -> TNodeId {
    let name = trait_setter_name(l, trait_, &accessor_name(l, getter));
    let getter_info = l.u.info(getter);
    let value = l.u.result_type(getter_info);
    let setter = define_setter(l, trait_, &name, value);
    let unit = l.u.class_ref(tasty::defn::UNIT);
    let param =
        l.u.define(symbol(&name_kinds::synthetic_param(0), Kind::Param, setter, tasty::Flags::default()));
    l.u.set_info(param, value);
    let param = l.param_def(param, span);
    let tpt = l.type_tree(unit, span);
    l.build().def_def(setter, &[&[param]], tpt, None, span)
}

/// The members class `class` gets from trait `mixin` it mixes in (dotty's `traitInits`,
/// `superCallOpt` and `setters`): the prefix of `call`, a getter without a body for each value it
/// does not override, one returning the next argument of `call` for each parameter
/// (`trait_params.rs`), a lazy value for each lazy value it does not override and each object
/// (`trait_lazies.rs`), the call `super[M].$init$()`, a setter with a `()` body for each setter;
/// the call at the start of `call`, else with the bodies at the point of the class's `span`, the
/// members without spans.
pub fn mixed_in(
    l: &mut Lower,
    class: SymbolId,
    mixin: SymbolId,
    call: Option<TraitCall>,
    span: Span,
) -> Result<Vec<TNodeId>> {
    let call = call.unwrap_or(TraitCall { span: Span::NONE, prefix: Vec::new(), args: Vec::new() });
    let (call_span, mut out) = (call.span, call.prefix);
    let mut args = call.args.into_iter();
    let decls = l.u.decls(mixin).unwrap_or_default();
    let setters: Vec<SymbolId> = decls
        .iter()
        .copied()
        .filter(|&s| is_setter(l, s) && !is_abstract_var_setter(l, class, mixin, s))
        .collect();
    for &getter in &decls {
        if is_param_accessor(l, getter) && !is_setter(l, getter) {
            out.push(super::trait_params::param_init(l, class, getter, args.next(), span)?);
        } else if l.u.is_module(getter)
            && (l.lifted.trait_bodies.contains_key(&getter) || is_js_object(l, getter))
        {
            let at = if span.exists() { Span::at(span.point()) } else { span };
            out.push(lazy_forwarder(l, class, mixin, getter, at)?);
        } else if l.u.is_module(getter) {
            out.push(module_forwarder(l, class, getter, span)?);
        } else if has(l.u, getter, LAZY) && has_body(l, getter) && implemented_by(l, class, getter) {
            let at = if span.exists() { Span::at(span.point()) } else { span };
            out.push(lazy_forwarder(l, class, mixin, getter, at)?);
        } else if is_trait_getter(l, getter) && !is_const_final(l, getter) && implemented_by(l, class, getter)
        {
            out.push(forwarder(l, class, getter, None));
        }
    }
    let at = if span.exists() { Span::at(span.point()) } else { span };
    if !l.u.no_inits(mixin) && function_class_arity(l, mixin).is_none() {
        let init = l.u.decls_named(mixin, nme::CONSTRUCTOR);
        let init = init.into_iter().next().expect("a trait constructor");
        let at = if call_span.exists() { Span::at(call_span.start()) } else { at };
        let sup = l.super_mix(class, mixin, at);
        let fun = l.select(sup, init, at);
        let unit = l.u.class_ref(tasty::defn::UNIT);
        let args = super::local_traits::init_args(l, class, init, at)?;
        let call = l.apply(fun, &args, unit, Span::NONE);
        out.push(l.positioned(call));
    }
    for setter in setters {
        let unit = l.unit_literal(at);
        out.push(forwarder(l, class, setter, Some(unit)));
    }
    Ok(out)
}

/// Whether the concrete member of `class` named as `getter` and, as it, without parameters is
/// `getter` (dotty's `isInImplementingClass`).
pub fn implemented_by(l: &mut Lower, class: SymbolId, getter: SymbolId) -> bool {
    if has(l.u, getter, PRIVATE) {
        return true;
    }
    let name = l.u.symbol(getter).name.clone();
    let site = l.u.this_type(class);
    for base in l.u.linearization(class) {
        for m in l.u.decls_named(base, &name) {
            let member = matches!(l.u.symbol(m).kind, Kind::Val | Kind::Def)
                && !has(l.u, m, PRIVATE)
                && !l.bridges.contains(&m);
            let param = is_param_accessor(l, m) && !is_setter(l, m);
            if member && (has_body(l, m) || is_trait_getter(l, m) || param) && matching(l, site, m, getter) {
                return m == getter;
            }
        }
    }
    false
}

/// A copy in `class` of accessor `member` with body `rhs` (dotty's `mkForwarderSym`), without a
/// span.
pub fn forwarder(l: &mut Lower, class: SymbolId, member: SymbolId, rhs: Option<TNodeId>) -> TNodeId {
    let span = Span::NONE;
    let m = l.u.symbol(member);
    let name = outside_name(l, member, &m.name);
    let target = m.target.as_deref().map(|t| outside_name(l, member, t));
    let (kind, flags) = (m.kind, m.flags.with(SYNTHETIC).without(PRIVATE).without(PARAMsetter));
    let sym = l.u.define(symbol(&name, kind, class, flags));
    if let Some(target) = target {
        l.u.set_target(sym, &target);
    }
    l.mixin.accessors.insert(sym, member);
    l.u.copy_annotations(member, sym, tasty::defn::TAILREC);
    let info = l.u.info(member);
    l.u.set_info(sym, info);
    let params = l.u.method(info).map(|m| m.params.to_vec()).unwrap_or_default();
    let defs: Vec<TNodeId> = params
        .into_iter()
        .map(|(n, t)| {
            let n = l.u.name(n).to_owned();
            let p = l.u.define(symbol(&n, Kind::Param, sym, tasty::Flags::default()));
            l.u.set_info(p, t);
            l.param_def(p, span)
        })
        .collect();
    let paramss: &[&[TNodeId]] = if kind == Kind::Def { &[&defs] } else { &[] };
    let result = l.u.result_type(info);
    let tpt = l.type_tree(result, span);
    l.build().def_def(sym, paramss, tpt, rhs, span)
}
