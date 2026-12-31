// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymUtils.scala
//   compiler/src/dotty/tools/dotc/transform/SyntheticMembers.scala
//! The mirror support dotty's `SyntheticMembers` gives objects (`addMirrorSupport`): the
//! companion of a case class extends `Mirror.Product` with `fromProduct`, a case object extends
//! `Mirror.Singleton`.

use super::anon_mirrors::anon_mirror_support;
use super::case_members::existing_def;
use super::enum_values::is_enum_value;
use super::from_product::from_product;
use super::sum_mirrors::{ChildRefs, enum_ordinal, is_generic_sum};
use super::unit_index::UnitIndex;
use crate::definitions::{symbol, type_ref};
use crate::symbols::has;
use crate::{Lower, Result};
use names::tpnme;
use syntax::ast::{Span, TName};
use tasty::tags::{CASE, ENUM, SEALED, SYNTHETIC};
use tasty::{Flags, Kind, SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree};

/// The parent object class `class` gets and its members, at `span`'s point.
pub fn mirror_support(
    l: &mut Lower,
    unit: &UnitIndex,
    class: SymbolId,
    span: Span,
) -> Result<Option<(SymbolId, Vec<TNodeId>)>> {
    if !l.before_inlining
        && let Ok(cc) = l.case_classes()
        && [cc.mirror_product, cc.mirror_singleton, cc.mirror_sum].iter().any(|&m| l.u.derives_from(class, m))
    {
        return Ok(None);
    }
    if let Some(kind) = l.tpd.anon_mirror(class) {
        return anon_mirror_support(l, unit, class, kind, span).map(Some);
    }
    if is_enum_value(l, class) {
        return Ok(Some((l.case_classes()?.mirror_singleton, Vec::new())));
    }
    if !l.u.is_module_class(class) {
        return Ok(None);
    }
    if has(l.u, class, CASE) {
        return Ok(Some((l.case_classes()?.mirror_singleton, Vec::new())));
    }
    let Some(linked) = linked_class(l, unit, class) else { return Ok(None) };
    let focus = Span::at(span.point());
    let is_enum = has(l.u, linked, SEALED) && has(l.u, linked, ENUM);
    let product = !is_enum && is_generic_product(l, linked);
    if !is_enum && !product && !(has(l.u, linked, SEALED) && is_generic_sum(l, unit, linked)) {
        return Ok(None);
    }
    let (mono, mono_ref) = mono_type(l, class, linked, focus);
    let cc = l.case_classes()?;
    let (parent, method) = if is_enum {
        (cc.mirror_sum, enum_ordinal(l, class, (linked, mono_ref), focus)?)
    } else if product {
        (cc.mirror_product, from_product(l, class, linked, (mono_ref, false), focus)?)
    } else {
        let refs = (mono_ref, ChildRefs::Reachable);
        (cc.mirror_sum, super::sum_mirrors::ordinal(l, unit, (class, linked), refs, focus)?)
    };
    Ok(Some((parent, mono.into_iter().chain(method).collect())))
}

/// Whether `class` has a concrete method `like`'s name of type `info` (dotty's `existingDef` in
/// `addMethod`): for a companion object the typer checked, the method it found
/// (`Typer::existing_mirror_method`).
pub fn has_mirror_method(l: &mut Lower, class: SymbolId, like: SymbolId, info: TypeId) -> bool {
    if let Some(existing) = l.tpd.mirror_method(class) {
        return existing.is_some();
    }
    let name = l.u.symbol(like).name.clone();
    let sym = l.u.define(symbol(&name, Kind::Def, class, Flags::default().with(SYNTHETIC)));
    l.u.set_info(sym, info);
    let existing = existing_def(l, class, sym).is_some();
    l.u.unenter(sym);
    existing
}

/// Whether `c` is a case class dotty gives a product mirror (`isGenericProduct`).
pub fn is_generic_product(l: &mut Lower, c: SymbolId) -> bool {
    let value_class = l.u.underlying(c).is_some();
    typer::sealed::is_product_shape(l.u, c, value_class)
}

/// `type MirroredMonoType = C[?, ...]` in object class `class` for its companion class `linked`,
/// at `focus`, unless `class` has such an alias; and the reference to the alias.
fn mono_type(l: &mut Lower, class: SymbolId, linked: SymbolId, focus: Span) -> (Option<TNodeId>, TypeId) {
    let this = type_ref(l.u, class);
    let this = l.u.intern_type(Type::This(this));
    let existing =
        l.u.member(class, tpnme::MIRRORED_MONO_TYPE).into_iter().find(|&m| l.u.alias_of(m).is_some());
    if let Some(alias) = existing {
        return (None, l.u.intern_type(Type::Sym(Some(this), alias)));
    }
    let alias = symbol(tpnme::MIRRORED_MONO_TYPE, Kind::Type, class, Flags::default().with(SYNTHETIC));
    let alias = l.u.define(alias);
    let linked = raw_type_ref(l, linked);
    let info = l.u.intern_type(Type::Alias(linked));
    l.u.set_info(alias, info);
    let rhs = l.type_tree(info, focus);
    let name = TName { name: l.names.intern(tpnme::MIRRORED_MONO_TYPE), is_type: true };
    let def = l.tpd.node(Tree::TypeDef { name, rhs }, focus, None, Some(alias));
    (Some(def), l.u.intern_type(Type::Sym(Some(this), alias)))
}

/// `c[? >: Nothing <: AnyKind, ...]`, a wildcard for each type parameter of class `c` (dotty's
/// `reachableRawTypeRef`).
fn raw_type_ref(l: &mut Lower, c: SymbolId) -> TypeId {
    let prefix = reachable_prefix(l, l.u.symbol(c).owner);
    with_wildcards(l, prefix, c)
}

/// Refers to child `c` of a sealed class without a path where dotty's `reachableTermRef` and
/// `reachableRawTypeRef` have none: a local object by its class; a member of a class whose `this`
/// class `from` is not in by the raw type of that class (`reachablePrefix`), `Owner#C` with
/// wildcard arguments, an object by its class.
pub fn raw_child_ref(l: &mut Lower, c: SymbolId, from: SymbolId) -> Option<TypeId> {
    let local_object = l.u.symbol(c).kind.is_term() && l.u.is_local(c);
    if local_object && l.u.module_class(c).is_some() {
        return Some(reachable_child_ref(l, c));
    }
    let owner =
        l.u.symbol(c).owner.filter(|&o| {
            l.u.is_class(o) && !l.u.is_module_class(o) && !super::local_free::within(l, from, o)
        })?;
    let prefix = raw_type_ref(l, owner);
    match l.u.symbol(c).kind.is_term() {
        true => {
            let class = l.u.module_class(c)?;
            Some(l.u.intern_type(Type::Sym(Some(prefix), class)))
        }
        false => Some(with_wildcards(l, Some(prefix), c)),
    }
}

/// `pre.c[? >: Nothing <: AnyKind, ...]`, a wildcard for each type parameter of class `c`.
fn with_wildcards(l: &mut Lower, prefix: Option<TypeId>, c: SymbolId) -> TypeId {
    let tycon = l.u.intern_type(Type::Sym(prefix, c));
    let params = l.u.type_params(c);
    if params.is_empty() {
        return tycon;
    }
    let any_kind = l.u.defn().any_kind;
    let any_kind = type_ref(l.u, any_kind);
    let wildcard = l.u.intern_type(Type::Bounds(tasty::NOTHING, any_kind));
    l.u.intern_applied(tycon, &vec![wildcard; params.len()])
}

/// Refers to child `c` of a sealed class from outside its owners, the objects of its prefix by
/// their paths: a class with wildcard arguments, an object by its value, a local one by its class
/// (dotty's `reachableRawTypeRef`, `reachableTermRef`).
pub fn reachable_child_ref(l: &mut Lower, c: SymbolId) -> TypeId {
    if !l.u.symbol(c).kind.is_term() {
        return raw_type_ref(l, c);
    }
    let owner = l.u.symbol(c).owner;
    if owner.is_some_and(|o| l.u.symbol(o).kind.is_term())
        && let Some(class) = l.u.module_class(c)
    {
        let no_prefix = l.u.intern_type(Type::NoPrefix);
        return l.u.intern_type(Type::Sym(Some(no_prefix), class));
    }
    let prefix = reachable_prefix(l, owner);
    l.u.intern_type(Type::Sym(prefix, c))
}

/// The prefix of a reference to a member of `owner`, an object by its path, not its `this`
/// (dotty's `reachableThisType`); `None` for a package or a term.
fn reachable_prefix(l: &mut Lower, owner: Option<SymbolId>) -> Option<TypeId> {
    let o = owner.filter(|&o| l.u.symbol(o).kind == Kind::Class)?;
    if l.u.is_module_class(o)
        && let Some(module) = l.u.source_module(o)
    {
        let outer = reachable_prefix(l, l.u.symbol(module).owner);
        return Some(l.u.intern_type(Type::Sym(outer, module)));
    }
    let outer = reachable_prefix(l, l.u.symbol(o).owner);
    let class = l.u.intern_type(Type::Sym(outer, o));
    Some(l.u.intern_type(Type::This(class)))
}

/// The companion class of object class `class` of the unit `unit` indexes; of a local one, the
/// class of its name among the statements that define it (dotty's `companionNamed`).
fn linked_class(l: &mut Lower, unit: &UnitIndex, class: SymbolId) -> Option<SymbolId> {
    let owner = l.u.symbol(class).owner?;
    if !l.u.symbol(owner).kind.is_term() {
        return l.u.companion_class(class);
    }
    let name = tasty::module_name(&l.u.symbol(class).name)?;
    let linked = |s: SymbolId| l.u.symbol(s).name == name && l.u.is_class(s) && !l.u.is_module_class(s);
    l.tpd.items(unit.block_of(class)?).iter().filter_map(|&s| l.tpd.sym(s)).find(|&s| linked(s))
}
