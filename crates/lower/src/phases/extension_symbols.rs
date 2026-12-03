// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ExtensionMethods.scala
//   compiler/src/dotty/tools/dotc/transform/ValueClasses.scala
// ExtensionMethods.scala: Copyright 2005-2013 LAMP/EPFL.
//! The extension method symbols `m$extension` of the methods of value classes.

use crate::Lower;
use crate::definitions::{symbol, type_ref};
use crate::symbols::has;
use names::{name_kinds, nme};
use tasty::tags::{FINAL, INLINE, MACRO, PRIVATE};
use tasty::{Flags, Kind, SymbolId, Type};

/// Whether method `m` has an extension method (dotty's `isMethodWithExtension`).
pub fn has_extension(l: &mut Lower, m: SymbolId) -> bool {
    let s = l.u.symbol(m);
    let Some(owner) =
        s.owner.filter(|_| s.kind == Kind::Def && !s.name.starts_with(name_kinds::SUPER_PREFIX))
    else {
        return false;
    };
    !l.u.is_constructor(m)
        && !l.super_accessors.contains_key(&m)
        && !has(l.u, m, INLINE)
        && !has(l.u, m, MACRO)
        && !l.u.is_trait(owner)
        && l.u.symbol(owner).kind == Kind::Class
        && l.u.underlying(owner).is_some()
}

/// The extension method `m$extension` of method `m` of a value class, in the companion object's
/// class: of type `($this: C)` then `m`'s with `C.this` as `$this`, inside `m`'s type parameters,
/// with `m`'s `@targetName`; entered once per method, so overloads get their own.
pub fn extension(l: &mut Lower, m: SymbolId) -> Option<SymbolId> {
    let class = l.u.symbol(m).owner?;
    let info = l.u.info(m);
    let module = l.u.companion_module(class)?;
    let module_class = l.u.module_class(module)?;
    if let Some(&found) = l.extensions.get(&m) {
        return Some(found);
    }
    let name = name_kinds::ext_meth(&l.u.symbol(m).name);
    let flags = match l.u.symbol(m).flags.has(PRIVATE) {
        true => Flags::default().with(FINAL).with(PRIVATE),
        false => Flags::default().with(FINAL),
    };
    let sym = l.u.define(symbol(&name, Kind::Def, module_class, flags));
    if let Some(target) = l.u.symbol(m).target.clone() {
        l.u.set_target(sym, &target);
    }
    l.extensions.insert(m, sym);
    let this = type_ref(l.u, class);
    let binder = l.u.fresh_binder();
    let params = [(l.u.intern_name(nme::SELF), this)];
    let (poly, result) = match *l.u.ty(info) {
        Type::Poly { binder, params, result } => (Some((binder, params)), result),
        Type::ByName(result) => (None, result),
        _ => (None, info),
    };
    let self_ref = l.u.intern_type(Type::Param(binder, 0));
    let result = l.u.map_type(result, &mut |u, t| {
        let Type::This(c) = *u.ty(t) else { return None };
        (u.class_symbol(c) == Some(class)).then_some(self_ref)
    });
    let mut info = l.u.intern_method(binder, &params, result, false, false);
    if let Some((binder, params)) = poly {
        info = l.u.intern_type(Type::Poly { binder, params, result: info });
    }
    l.u.set_info(sym, info);
    Some(sym)
}
