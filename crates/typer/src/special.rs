// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//! Symbols the typer enters itself where the library has none.

use crate::defn::{IMMUTABLE_SEQ, type_ref};
use names::{name_kinds, nme};
use tasty::{Flags, Kind, Symbol, SymbolId, Type, Universe};

/// The declaration `name` of `kind` already entered in `owner`, loading nothing.
pub fn entered(u: &Universe, owner: SymbolId, name: &str, kind: Kind) -> Option<SymbolId> {
    u.symbol(owner).decls.iter().copied().find(|&d| u.symbol(d).name == name && u.symbol(d).kind == kind)
}

/// The symbol `name` of kind `kind` in `owner`, defined with `flags` if no one has.
pub fn special(u: &mut Universe, owner: SymbolId, name: &str, kind: Kind, flags: Flags) -> SymbolId {
    if let Some(s) = entered(u, owner, name, kind) {
        return s;
    }
    u.define(Symbol {
        name: name.into(),
        kind,
        owner: Some(owner),
        flags,
        target: None,
        is_extern: false,
        name_kind: tasty::NameKind::Simple,
        decls: Vec::new(),
        tree: None,
    })
}

/// Determines dotty's `RepeatedParamClass`, defined if no one has: `class <repeated>[+T0] extends
/// Object, Seq[T0]`, the class of `T*`, so that a repeated argument conforms to `Seq[T]` and has
/// its members.
pub fn repeated_param_class(u: &mut Universe) -> SymbolId {
    let scala = u.enter_package("scala");
    if let Some(c) = entered(u, scala, nme::REPEATED_PARAM_CLASS, Kind::Class) {
        return c;
    }
    let synthetic = Flags::default().with(tasty::tags::SYNTHETIC);
    let class = special(u, scala, nme::REPEATED_PARAM_CLASS, Kind::Class, synthetic);
    let covariant = Flags::default().with(tasty::tags::COVARIANT);
    let param = special(u, class, "T0", Kind::TypeParam, covariant);
    let bounds = u.intern_type(Type::Bounds(tasty::NOTHING, tasty::ANY));
    u.set_info(param, bounds);

    let param = u.intern_type(Type::Sym(None, param));
    let (package, name) = IMMUTABLE_SEQ.rsplit_once('.').expect("a full name");
    let package = u.enter_package(package);
    let package = u.intern_type(Type::Package(package));
    let prefix = u.intern_type(Type::This(package));
    let name = u.intern_name(name);
    let seq = u.intern_type(Type::TypeRef(prefix, name));
    let seq = u.intern_applied(seq, &[param]);
    let object = type_ref(u, u.defn().object);
    u.set_parents(class, vec![object, seq]);
    class
}

/// The info of `scala.&` if `and`, else of `scala.|`: `[X0, X1] =>> X0 & X1` or `X0 | X1`
/// (dotty's `Definitions.andType`, `orType`).
pub fn and_or_alias(u: &mut Universe, and: bool) -> tasty::TypeId {
    let binder = u.fresh_binder();
    let bounds = u.intern_type(Type::Bounds(tasty::NOTHING, tasty::ANY));
    let params = [(u.intern_name("X0"), bounds), (u.intern_name("X1"), bounds)];
    let (a, b) = (u.intern_type(Type::Param(binder, 0)), u.intern_type(Type::Param(binder, 1)));
    let result = u.intern_type(if and { Type::And(a, b) } else { Type::Or(a, b, false) });
    let lambda = u.intern_lambda(binder, &params, result);
    u.intern_type(Type::Alias(lambda))
}

/// Defines `scala.&` and `scala.|` in package `scala` unless the universe has them.
pub fn define_and_or(u: &mut Universe, scala: SymbolId) {
    for (name, and) in [(nme::AND, true), (nme::OR, false)] {
        if entered(u, scala, name, Kind::Type).is_none() {
            let s = special(u, scala, name, Kind::Type, Flags::default().with(tasty::tags::SYNTHETIC));
            let alias = and_or_alias(u, and);
            u.set_info(s, alias);
        }
    }
}

/// Defines `scala.implicit`, the abstract type `summonFrom`'s patterns are typed against, unless
/// the universe has it, and returns its type (dotty's `ImplicitScrutineeTypeRef`).
pub fn implicit_scrutinee(u: &mut Universe, scala: SymbolId) -> tasty::TypeId {
    let sym = special(u, scala, nme::IMPLICIT_SCRUTINEE, Kind::Type, Flags::default());
    let bounds = u.intern_type(Type::Bounds(tasty::NOTHING, tasty::ANY));
    u.set_info(sym, bounds);
    type_ref(u, sym)
}

/// dotty's `<special-ops>.spread[T](x$0: Any): T`, defined if no one has.
pub fn spread_method(u: &mut Universe) -> SymbolId {
    let ops = u.enter_package(nme::OPS_PACKAGE);
    if let Some(s) = entered(u, ops, nme::SPREAD, Kind::Def) {
        return s;
    }
    let (poly, method) = (u.fresh_binder(), u.fresh_binder());
    let param = u.intern_type(Type::Param(poly, 0));
    let params = [(u.intern_name(&name_kinds::synthetic_param(0)), tasty::ANY)];
    let result = u.intern_method(method, &params, param, false, false);
    let bounds = u.intern_type(Type::Bounds(tasty::NOTHING, tasty::ANY));
    let params = [(u.intern_name("T"), bounds)];
    let info = u.intern_poly(poly, &params, result);
    let spread = special(u, ops, nme::SPREAD, Kind::Def, Flags::default());
    u.set_info(spread, info);
    spread
}

/// dotty's `<special-ops>.throw(x: Throwable): Nothing`, defined if no one has.
pub fn throw_method(u: &mut Universe) -> SymbolId {
    let ops = u.enter_package(nme::OPS_PACKAGE);
    if let Some(t) = entered(u, ops, nme::THROW, Kind::Def) {
        return t;
    }
    let throwable = u.class_ref("java.lang.Throwable");
    let nothing = type_ref(u, u.defn().nothing);
    let binder = u.fresh_binder();
    let params = [(u.intern_name("x"), throwable)];
    let info = u.intern_method(binder, &params, nothing, false, false);
    let throw = special(u, ops, nme::THROW, Kind::Def, Flags::default());
    u.set_info(throw, info);
    throw
}
