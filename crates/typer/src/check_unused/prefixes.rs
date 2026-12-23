// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//! The prefixes and symbols of the types of references, as `CheckUnused` resolves them.

use crate::Typer;
use tasty::{SymbolId, Type, TypeId};

/// The prefix of reference type `tpe`, of a package its enclosing package (dotty's
/// `normalizedPrefix`).
pub fn prefix_of(typer: &mut Typer, tpe: TypeId) -> Option<TypeId> {
    match *typer.u.ty(tpe) {
        Type::Sym(prefix, _) => prefix.filter(|&p| *typer.u.ty(p) != Type::NoPrefix),
        Type::TypeRef(prefix, _) | Type::TermRef(prefix, _) => Some(prefix),
        Type::Package(p) => {
            let owner = typer.u.symbol(p).owner?;
            Some(typer.u.intern_type(Type::Package(owner)))
        }
        Type::Applied(tycon, _) => prefix_of(typer, tycon),
        Type::This(inner) => prefix_of(typer, inner),
        _ => None,
    }
}

/// The class of the values of type `t`: an object's class, a package (dotty's `classSymbol`).
pub fn class_of(typer: &mut Typer, t: TypeId) -> Option<SymbolId> {
    match *typer.u.ty(t) {
        Type::Package(p) => Some(p),
        Type::This(inner) => class_of(typer, inner),
        Type::Sym(_, s) if typer.u.is_module(s) => typer.u.module_class(s),
        Type::Sym(_, s) if typer.u.symbol(s).is_term() => {
            let info = typer.u.info(s);
            typer.u.class_symbol(info)
        }
        _ => typer.u.class_symbol(t),
    }
}

/// The symbol type `t` refers to, of an applied type its constructor's (dotty's `typeSymbol`).
pub fn type_symbol(typer: &mut Typer, t: TypeId) -> Option<SymbolId> {
    match *typer.u.ty(t) {
        Type::Sym(_, s) => Some(s),
        Type::TypeRef(..) => typer.u.resolve_ref(t),
        Type::Applied(tycon, _) => type_symbol(typer, tycon),
        _ => typer.u.class_symbol(t),
    }
}

/// Whether `c` is the root or the empty package.
pub fn is_effective_root(typer: &Typer, c: SymbolId) -> bool {
    c == typer.u.root()
        || typer.u.symbol(c).is_package() && typer.u.symbol(c).name == names::nme::EMPTY_PACKAGE
}
