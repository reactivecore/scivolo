// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/SuperAccessors.scala
//   compiler/src/dotty/tools/dotc/transform/ProtectedAccessors.scala
//   compiler/src/dotty/tools/dotc/transform/AccessProxies.scala
//! Which references to protected members need accessors, for the TASTy pickler and the lowering.

use crate::typer::Refusal;
use names::java_chars::is_java_identifier_part;
use tasty::tags::{PROTECTED, PROTECTEDqualified, STATIC};
use tasty::{Kind, SymbolId, Universe};

/// Whether a reference to `sym` from class `class` needs an accessor unless `class` derives from
/// the owner of `sym` (dotty's `needsAccessorIfNotInSubclass`).
pub fn needs_accessor_if_not_in_subclass(u: &mut Universe, sym: SymbolId, class: SymbolId) -> bool {
    let s = u.symbol(sym);
    let (kind, flags, owner) = (s.kind, s.flags, s.owner);
    matches!(kind, Kind::Def | Kind::Val)
        && (flags.has(PROTECTED) || flags.has(PROTECTEDqualified))
        && !u.is_constructor(sym)
        && !u.is_annotated(sym, crate::defn::PUBLIC_IN_BINARY)
        && owner.is_some_and(|o| !u.is_trait(o))
        && !is_java_static(u, sym)
        && !inside_boundary_of(u, sym, class)
}

/// Whether `class` lies in the access boundary of `sym`: its `protected[q]` qualifier or else its
/// package, or the qualifier's companion (`ProtectedAccessors.insideBoundaryOf`).
fn inside_boundary_of(u: &mut Universe, sym: SymbolId, class: SymbolId) -> bool {
    let Some(boundary) = u.access_qualifier(sym) else { return within(u, class, package_of(u, sym)) };
    if within(u, class, boundary) {
        return true;
    }
    let linked = match u.is_module_class(boundary) {
        true => u.companion_class(boundary),
        false => u.companion_module(boundary).and_then(|m| u.module_class(m)),
    };
    linked.is_some_and(|l| within(u, class, l))
}

/// Whether `sym` selected on `this` from class `class` needs a super accessor in the trait
/// hosting its accessor (`SuperAccessors.transformSelect`); `Err` for a Java-defined member or a
/// member of a JDK class but `Object` in a class deriving from its owner, which dotty rejects.
pub fn super_accessor_needed(u: &mut Universe, sym: SymbolId, class: SymbolId) -> Result<bool, Refusal> {
    if !needs_accessor_if_not_in_subclass(u, sym, class)
        || !host_for_accessor_of(u, sym, class).is_some_and(|h| u.is_trait(h))
    {
        return Ok(false);
    }
    let owner = u.symbol(sym).owner.expect("a member's owner");
    if !u.derives_from(class, owner) {
        return Ok(true);
    }
    match (is_jdk(u, owner) || u.is_java_defined(sym)) && !u.has_full_name(owner, "java.lang.Object") {
        true => Err(Refusal::gap("protected Java members on `this` in concrete trait methods")),
        false => Ok(false),
    }
}

/// The closest class enclosing `from` that derives from the owner of `sym` or whose object owns
/// it (dotty's `hostForAccessorOf`).
pub fn host_for_accessor_of(u: &mut Universe, sym: SymbolId, from: SymbolId) -> Option<SymbolId> {
    let owner = u.symbol(sym).owner?;
    let companion = u.is_module_class(owner).then(|| u.companion_class(owner)).flatten();
    let mut c = from;
    loop {
        if u.is_class(c) && (u.derives_from(c, owner) || Some(c) == companion) {
            return Some(c);
        }
        c = u.symbol(c).owner?;
    }
}

/// Java's `static`, which `@main` proxies carry; the methods and values of javalib's objects
/// that stand for the static members of JDK classes; and the library's `@static` members.
pub fn is_java_static(u: &mut Universe, s: SymbolId) -> bool {
    let member = matches!(u.symbol(s).kind, Kind::Def | Kind::Val) && !u.is_module(s);
    u.symbol(s).flags.has(STATIC)
        || (member && u.symbol(s).owner.is_some_and(|o| is_jdk_object(u, o)))
        || (u.symbol(s).tree.is_some() && u.is_annotated(s, tasty::defn::STATIC_ANNOT))
}

/// Whether class `c` is the class of a javalib object in a JDK package or of an object of the JDK
/// jars that stands for a JDK class, or of a Java class's stub object.
pub fn is_jdk_object(u: &Universe, c: SymbolId) -> bool {
    let jdk = || in_jdk_package(u, c) || u.is_from_jdk_jars(c);
    u.may_be_java(c) && u.is_module_class(c) && jdk() || u.is_java_statics(c)
}

/// Whether class `c` is a JDK class: Java-defined in a `java.` or `javax.` package.
pub fn is_jdk(u: &Universe, c: SymbolId) -> bool {
    u.may_be_java(c) && in_jdk_package(u, c)
}

/// Whether the full name of `s` starts with `java.` or `javax.`.
pub fn in_jdk_package(u: &Universe, s: SymbolId) -> bool {
    u.full_name_starts_with(s, "java.") || u.full_name_starts_with(s, "javax.")
}

/// Determines whether protected member `m` of a `java.`/`javax.` class is javalib's alone: missing
/// from the JDK's class file, or, without a JDK, named by no Java identifier, as `Integer`'s `+`,
/// or declared by a class final in the JDK, as `Integer`'s `toDouble`.
pub fn javalib_only(u: &mut Universe, m: SymbolId) -> bool {
    let s = u.symbol(m);
    let Some(owner) = s.owner.filter(|&o| in_jdk_package(u, o)) else { return false };
    !s.name.chars().all(is_java_identifier_part)
        || u.jdk_lacks(m)
        || !u.has_jdk() && u.is_class_final_as_in_jdk(owner)
}

/// Whether `s` is `c` or defined in it.
pub fn within(u: &Universe, mut s: SymbolId, c: SymbolId) -> bool {
    loop {
        if s == c {
            return true;
        }
        let Some(o) = u.symbol(s).owner else { return false };
        s = o;
    }
}

/// The package `s` is in.
fn package_of(u: &Universe, mut s: SymbolId) -> SymbolId {
    while u.symbol(s).kind != Kind::Package {
        s = u.symbol(s).owner.expect("an owner up to a package");
    }
    s
}
