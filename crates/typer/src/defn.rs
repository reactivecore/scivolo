// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/TypeUtils.scala
//! The well-known symbols of `tasty::defn`, and the types of references to symbols.

use tasty::{Kind, SymbolId, Type, TypeId, Universe};

pub use tasty::defn::*;

/// The prefix of the full names of the compile-time type operations, `scala.compiletime.ops.int.+`.
pub const COMPILETIME_OPS: &str = "scala.compiletime.ops.";

/// The annotation that makes a member public in the binary, for inline code to call.
pub const PUBLIC_IN_BINARY: &str = "scala.annotation.publicInBinary";

/// The primitive value classes with the classes that box their values.
pub const BOXED: [(&str, &str); 9] = [
    ("scala.Byte", "java.lang.Byte"),
    ("scala.Short", "java.lang.Short"),
    ("scala.Char", "java.lang.Character"),
    ("scala.Int", "java.lang.Integer"),
    ("scala.Long", "java.lang.Long"),
    ("scala.Float", "java.lang.Float"),
    ("scala.Double", "java.lang.Double"),
    ("scala.Boolean", "java.lang.Boolean"),
    ("scala.Unit", "scala.runtime.BoxedUnit"),
];

/// The prefix of references to members of `owner`: a package, or the `this` of a class.
pub fn owner_prefix(u: &mut Universe, owner: SymbolId) -> TypeId {
    match u.symbol(owner).kind {
        Kind::Package => u.intern_type(Type::Package(owner)),
        _ => {
            let class = type_ref(u, owner);
            u.intern_type(Type::This(class))
        }
    }
}

/// Prefix `t`, the package's reference for the `this` of a package and for a path to a package.
pub fn package_ref(u: &mut Universe, t: TypeId) -> TypeId {
    let t = u.this_of(t).filter(|&c| matches!(u.ty(c), Type::Package(_))).unwrap_or(t);
    match u.package_of(t) {
        Some(p) => u.intern_type(Type::Package(p)),
        None => t,
    }
}

/// The type of a reference to `s` from where its owner's members are visible (dotty's
/// `typeRef`/`termRef`); a local symbol, owned by a term, and a member of a package have no
/// prefix.
pub fn type_ref(u: &mut Universe, s: SymbolId) -> TypeId {
    let class = u.symbol(s).kind == Kind::Class;
    let class_owner = |o: SymbolId| match u.symbol(o).kind {
        Kind::Class => true,
        Kind::Type | Kind::TypeParam => !class,
        _ => false,
    };
    let prefix = u.symbol(s).owner.filter(|&o| class_owner(o)).map(|o| owner_prefix(u, o));
    u.intern_type(Type::Sym(prefix, s))
}

/// The type of a reference to `sym` through `prefix` (dotty's `TermRef`/`TypeRef`), a member of
/// a package object through the object (`makePackageObjPrefixExplicit`) but an opaque type of
/// the unit, and a type of a package object with opaque types (`isTransparentPackageObject`),
/// through its `this`.
pub fn ref_type(u: &mut Universe, prefix: Option<TypeId>, sym: SymbolId) -> TypeId {
    if u.symbol(sym).kind == Kind::Package {
        return u.intern_type(Type::Package(sym));
    }
    let s = u.symbol(sym);
    let opaque = s.kind == Kind::Type && s.flags.has(tasty::tags::OPAQUE) && s.tree.is_none();
    let type_name = !s.kind.is_term();
    let in_package_object = |u: &mut Universe, c: TypeId| {
        let transparent =
            |u: &Universe, c: SymbolId| !type_name || !u.symbol(c).flags.has(tasty::tags::OPAQUE);
        !opaque && u.class_symbol(c).is_some_and(|c| is_named_package_object(u, c) && transparent(u, c))
    };
    let prefix = match prefix.map(|p| package_ref(u, p)).map(|p| *u.ty(p)) {
        Some(Type::Package(p)) => package_object_prefix(u, Some(p), sym).or(prefix),
        Some(Type::This(c)) if in_package_object(u, c) => package_object_prefix(u, None, sym).or(prefix),
        _ => prefix,
    };
    u.intern_type(Type::Sym(prefix, sym))
}

/// Whether `c` is declared in a package under a package object's class name: `package$`, or a
/// file's `<name>$package$`.
pub fn is_named_package_object(u: &Universe, c: SymbolId) -> bool {
    let s = u.symbol(c);
    s.owner.is_some_and(|o| u.symbol(o).kind == Kind::Package) && tasty::is_package_object_name(&s.name)
}

/// The reference to the package object that declares `sym`, if one does, else to the object
/// `package` of package `pkg` if it inherits `sym` (dotty's `packageObjFor`).
fn package_object_prefix(u: &mut Universe, pkg: Option<SymbolId>, sym: SymbolId) -> Option<TypeId> {
    let owner = u.symbol(sym).owner.filter(|&o| u.symbol(o).kind == Kind::Class)?;
    let inheriting = pkg.and_then(|pkg| inheriting_package_object(u, pkg, owner));
    let in_package = u.symbol(owner).owner.is_some_and(|o| u.symbol(o).kind == Kind::Package);
    let module = u.source_module(inheriting.or(in_package.then_some(owner))?)?;
    Some(type_ref(u, module))
}

/// The class of the object `package` of package `pkg` if it inherits the members of class
/// `owner`, another class.
pub fn inheriting_package_object(u: &mut Universe, pkg: SymbolId, owner: SymbolId) -> Option<SymbolId> {
    let objects = u.package_objects(pkg).ok()?;
    objects
        .into_iter()
        .find(|&o| o != owner && u.symbol(o).name == "package$" && u.linearization(o).contains(&owner))
}

/// Finds the class of the package object that member `sym` of package `prefix` (the package or
/// its `this`) is selected from: the one declaring it, else the object `package` inheriting it.
pub fn selected_package_object(u: &mut Universe, prefix: TypeId, sym: SymbolId) -> Option<SymbolId> {
    let prefix = package_ref(u, prefix);
    let Type::Package(pkg) = *u.ty(prefix) else { return None };
    let owner = u.symbol(sym).owner.filter(|&o| u.symbol(o).kind == Kind::Class)?;
    match is_named_package_object(u, owner) {
        true => Some(owner),
        false => inheriting_package_object(u, pkg, owner),
    }
}

/// Determines the class that `t` refers to through aliases and annotations, not through the
/// bounds of an abstract type or type parameter (the class for which dotty's `isRef` holds).
pub fn referenced_class(u: &mut Universe, t: TypeId) -> Option<SymbolId> {
    let t = u.dealias(t);
    let s = match *u.ty(t) {
        Type::Sym(_, s) => s,
        Type::TypeRef(..) => u.resolve_ref(t)?,
        _ => return None,
    };
    (u.symbol(s).kind == Kind::Class).then_some(s)
}

/// Tells whether class `c` is the module class of Scala.js's object `js.|` under Scala.js.
pub fn is_pseudo_union_module(u: &mut Universe, c: SymbolId) -> bool {
    u.modes.scala_js && u.full_name(c).strip_suffix('$') == Some(PSEUDO_UNION)
}

/// `class[args]`.
pub fn applied(u: &mut Universe, class: SymbolId, args: Vec<TypeId>) -> TypeId {
    let tycon = type_ref(u, class);
    u.intern_applied(tycon, &args)
}
