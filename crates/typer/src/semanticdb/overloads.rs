// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/SemanticSymbolBuilder.scala
//   compiler/src/dotty/tools/dotc/core/classfile/ClassfileParser.scala

use classfile::{ACC_FINAL, ACC_PRIVATE, ACC_STATIC, ACC_SYNTHETIC, ClassInfo, MemberInfo};
use names::nme;
use std::sync::Arc;
use tasty::tags::{MUTABLE, OBJECT};
use tasty::{Kind, SymbolId, Universe, descriptor_erasure};

/// Determines whether `sym` is a Java class, object or member: entered from a class file, or of
/// a JDK class of the library (dotty's `JavaDefined`).
pub fn is_java(u: &mut Universe, sym: SymbolId) -> bool {
    u.is_java_defined(sym) || jdk_class(u, sym).is_some()
}

/// Determines whether `sym` is a field of its class: a value or a parameter of the class
/// (dotty's `ParamAccessor`), not one of a method.
pub fn is_field(u: &Universe, sym: SymbolId) -> bool {
    let s = u.symbol(sym);
    let class_owner = || s.owner.is_some_and(|o| u.is_class(o));
    s.kind == Kind::Val || s.kind == Kind::Param && class_owner()
}

/// Determines whether `sym` is a `var`: a mutable field or local value (dotty's `Mutable`).
pub fn is_var(u: &Universe, sym: SymbolId) -> bool {
    is_field(u, sym) && u.symbol(sym).flags.has(MUTABLE)
}

/// Determines the n of the `(+n)` in the name of method or `var` `sym`: its position among the
/// methods and `var`s of its name its owner declares, the synthetic ones last, those of a Java
/// object's class after its class's; none for the first or one not declared there (dotty's
/// `addOverloadIdx`). The members of a JDK class are those of its class file, in its order.
pub fn overload_index(u: &mut Universe, sym: SymbolId) -> Option<usize> {
    let owner = u.symbol(sym).owner?;
    let position = match u.jdk_class_of(owner) {
        Some(info) => jdk_position(u, sym, owner, &info),
        None => declared_position(u, sym, owner),
    };
    position.filter(|&i| i > 0)
}

/// The class file of the JDK class of class `sym`, of the class of object `sym`, or of the owner
/// of member `sym`.
fn jdk_class(u: &mut Universe, sym: SymbolId) -> Option<Arc<ClassInfo>> {
    let class = match u.symbol(sym).kind {
        Kind::Class => Some(sym),
        _ if u.is_module(sym) => u.module_class(sym),
        _ => u.symbol(sym).owner,
    };
    class.filter(|&c| u.is_class(c)).and_then(|c| u.jdk_class_of(c))
}

/// The position of `sym` among the methods and `var`s of its name `owner` declares.
fn declared_position(u: &mut Universe, sym: SymbolId, owner: SymbolId) -> Option<usize> {
    let name = u.symbol(sym).name.clone();
    let mut decls = Vec::new();
    if u.is_module_class(owner) && is_java(u, owner) {
        decls.extend(u.companion_class(owner).map(|c| u.decls_named(c, &name)).unwrap_or_default());
    }
    decls.extend(u.decls_named(owner, &name));
    let alternative = |&s: &SymbolId| u.symbol(s).kind == Kind::Def || is_var(u, s);
    let (written, synthetic): (Vec<_>, Vec<_>) =
        decls.into_iter().filter(alternative).partition(|&s| !u.symbol(s).is_synthetic());
    written.into_iter().chain(synthetic).position(|s| s == sym)
}

/// The position of `sym`, a member of JDK class `owner` or of its object's class, among the
/// methods and non-final fields of its name that class file `info` declares and dotty's class
/// file reader enters: the instance ones, then for a static member the static ones; in each, the
/// fields first.
fn jdk_position(u: &mut Universe, sym: SymbolId, owner: SymbolId, info: &ClassInfo) -> Option<usize> {
    let s = u.symbol(sym);
    let (name, method) = (s.name.clone(), s.kind == Kind::Def);
    let statics = u.symbol(owner).flags.has(OBJECT);
    let erased = method.then(|| u.erased_method(sym));
    let entered = |d: &MemberInfo| {
        d.name == name && (d.access & (ACC_PRIVATE | ACC_SYNTHETIC) == 0 || d.name == nme::CONSTRUCTOR)
    };
    let group = |is_static: bool| {
        let fields = info.fields.iter().filter(|f| f.access & ACC_FINAL == 0).map(|f| (f, false));
        let all = fields.chain(info.methods.iter().map(|m| (m, true)));
        all.filter(move |(d, _)| entered(d) && (d.access & ACC_STATIC != 0) == is_static)
    };
    let mut alternatives: Vec<(&MemberInfo, bool)> = group(false).collect();
    if statics {
        alternatives.extend(group(true));
    }
    alternatives.iter().position(|&(d, is_method)| {
        let same_erasure = erased.as_ref().is_none_or(|(params, result)| {
            descriptor_erasure(&d.descriptor)
                .is_some_and(|(ps, r)| ps == *params && (name == nme::CONSTRUCTOR || r == *result))
        });
        is_method == method && (d.access & ACC_STATIC != 0) == statics && same_erasure
    })
}
