// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/classfile/ClassfileParser.scala
//! A class of a class file entered (dotty's `parseClass`, `parseMember`): the class with its
//! type parameters, parents and instance members, its object's class with the static ones.

use super::super::builtin::synthetic;
use super::super::{Kind, SymbolId, Universe};
use super::constant::constant_type;
use super::method_type::method_type;
use super::signature_polymorphic::is_signature_polymorphic;
use super::signatures::{Sig, Var, bounded_by_object, bounds, cooked};
use super::{annotation, inner, nullness, visibility};
use crate::tags::{ABSTRACT, FINAL, LOCAL, MUTABLE, OBJECT, PRIVATE, SEALED, STATIC, TRAIT};
use crate::types::Type;
use classfile::*;
use names::nme;

/// The class being entered: it, its object's class, its type parameters with their bounds' text,
/// and the type variables in scope, the first `outer` those of the enclosing classes.
pub struct Owners<'a> {
    pub class: SymbolId,
    pub statics: SymbolId,
    pub params: Vec<(String, &'a str)>,
    pub vars: Vec<Var>,
    pub outer: usize,
}

/// Enters class `info` of Java access flags `access` into package or class `pkg` as `simple`
/// with its object: the class, the object's class and the object; none, with nothing entered,
/// if its signature is one this reader refuses.
pub fn enter(
    u: &mut Universe,
    pkg: SymbolId,
    simple: &str,
    info: &ClassInfo,
    access: u16,
) -> Option<Vec<SymbolId>> {
    let interface = access & ACC_INTERFACE != 0;
    let mut flags = Vec::new();
    let enum_sealed = access & ACC_ENUM != 0 && info.fields.iter().any(|f| f.access & ACC_ENUM != 0);
    let sealed = enum_sealed || !info.permitted.is_empty();
    flags.extend(if interface { &[TRAIT, ABSTRACT][..] } else { &[] });
    flags.extend((!interface && (enum_sealed || access & ACC_ABSTRACT != 0)).then_some(ABSTRACT));
    flags.extend((access & ACC_FINAL != 0).then_some(FINAL));
    flags.extend(sealed.then_some(SEALED));
    let visible = visibility::modifiers(access);
    flags.extend(visible);
    let class = synthetic(u, pkg, simple, Kind::Class, &flags);
    let object = u.types.intern(Type::Sym(None, u.defn().object));
    let object_flags = [&[OBJECT, FINAL][..], visible].concat();
    let statics = synthetic(u, pkg, &format!("{simple}$"), Kind::Class, &object_flags);
    u.parents.insert(statics, vec![object]);
    let module = synthetic(u, pkg, simple, Kind::Val, &object_flags);
    let module_type = u.types.intern(Type::Sym(None, statics));
    u.infos.insert(module, module_type);
    let entered = [class, statics, module];
    let Ok(owners) = class_signature(u, class, statics, info) else {
        entered.into_iter().for_each(|s| u.unenter(s));
        return None;
    };
    entered.into_iter().for_each(|s| visibility::qualify(u, s, access));
    u.loaders.java_stubs.extend(entered);
    u.loaders.classfile_classes.extend(entered);
    if is_deprecated(&info.annotations) {
        u.loaders.classfile_deprecated.insert(class);
    }
    if !info.permitted.is_empty() {
        u.loaders.classfile_permitted.insert(class, info.permitted.clone());
    }
    let default = interface_constructor(info, access);
    let members =
        info.fields.iter().map(|f| (f, false)).chain(info.methods.iter().chain(&default).map(|m| (m, true)));
    let members: Vec<SymbolId> =
        members.filter_map(|(m, method)| member(u, &owners, m, method).ok()?).collect();
    annotation::enter(u, class, info, &members);
    Some(entered.to_vec())
}

/// The public constructor `<init>()` of an interface but an annotation whose class file declares
/// none, as `new java.util.EventListener() {}` calls (dotty's `doEnsureConstructor` of a Java
/// trait; an annotation gets its own, `addAnnotationConstructor`).
fn interface_constructor(info: &ClassInfo, access: u16) -> Option<MemberInfo> {
    let declared = info.methods.iter().any(|m| m.name == nme::CONSTRUCTOR);
    let interface = access & ACC_INTERFACE != 0 && access & ACC_ANNOTATION == 0;
    (interface && !declared).then(|| MemberInfo {
        access: ACC_PUBLIC,
        name: nme::CONSTRUCTOR.to_owned(),
        descriptor: "()V".to_owned(),
        signature: None,
        constant: None,
        annotation_default: false,
        param_names: Vec::new(),
        annotations: Vec::new(),
    })
}

/// The class's type parameters entered and its parents set, from its signature or else its
/// superclass and interfaces; `Object` for `<FromJavaObject>` among the parents.
fn class_signature<'a>(
    u: &mut Universe,
    class: SymbolId,
    statics: SymbolId,
    info: &'a ClassInfo,
) -> Result<Owners<'a>, String> {
    let object = u.types.intern(Type::Sym(None, u.defn().object));
    let from_java_object = u.types.intern(Type::Sym(None, u.defn().from_java_object));
    let mut vars = inner::enclosing_vars(u, class);
    let outer = vars.len();
    let Some(signature) = info.signature.as_deref() else {
        let names = info.superclass.iter().chain(&info.interfaces);
        let mut parents =
            names.map(|n| if n == "java/lang/Object" { object } else { cooked(u, n) }).collect();
        u.adjust_for_boxed_unit(class, &mut parents);
        u.parents.insert(class, parents);
        return Ok(Owners { class, statics, params: Vec::new(), vars, outer });
    };
    let mut sig = Sig::new(signature);
    let params = sig.type_params(u)?;
    let mut syms = Vec::new();
    for (name, b) in &params {
        let p = synthetic(u, class, name, Kind::TypeParam, &[PRIVATE, LOCAL]);
        syms.push(p);
        vars.push((name.clone(), u.types.intern(Type::Sym(None, p)), bounded_by_object(b)));
    }
    for (&p, (_, b)) in syms.iter().zip(&params) {
        let bounds = bounds(u, b, &vars)?;
        u.infos.insert(p, bounds);
    }
    let mut parents = Vec::new();
    while !sig.at_end() {
        let parent = sig.ty(u, &vars)?;
        parents.push(if parent == from_java_object { object } else { parent });
    }
    u.adjust_for_boxed_unit(class, &mut parents);
    u.parents.insert(class, parents);
    Ok(Owners { class, statics, params, vars, outer })
}

/// Enters field or method `m` unless it is synthetic, a bridge, a static initializer or private
/// but a constructor:
/// the member entered, or the refusal of a signature this reader refuses or of a native varargs
/// method outside `MethodHandle` and `VarHandle` (dotty's `isSignaturePolymorphic`).
pub fn member(
    u: &mut Universe,
    owners: &Owners,
    m: &MemberInfo,
    method: bool,
) -> Result<Option<SymbolId>, String> {
    let artifact = m.access & ACC_SYNTHETIC != 0 || method && m.access & ACC_BRIDGE != 0;
    let polymorphic = method && m.access & (ACC_NATIVE | ACC_VARARGS) == ACC_NATIVE | ACC_VARARGS;
    let private = m.access & ACC_PRIVATE != 0 && !(method && m.name == nme::CONSTRUCTOR);
    if private || artifact || m.name == nme::STATIC_CONSTRUCTOR {
        return Ok(None);
    }
    if polymorphic && !is_signature_polymorphic(u, owners.class, m) {
        return Err(format!("signature polymorphic method {}", m.name));
    }
    let is_static = m.access & ACC_STATIC != 0;
    let owner = if is_static { owners.statics } else { owners.class };
    let text = m.signature.as_deref().unwrap_or(&m.descriptor);
    let info = match (method, &m.constant) {
        (true, _) => method_type(u, owners, m, text),
        (false, Some(c)) => constant_type(u, &m.descriptor, c),
        (false, _) => Sig::new(text).ty(u, &owners.vars),
    };
    let info = info?;
    let mut flags = visibility::modifiers(m.access).to_vec();
    if method {
        flags.extend((m.access & ACC_FINAL != 0).then_some(FINAL));
    } else {
        flags.extend(is_static.then_some(STATIC));
        flags.push(if m.access & ACC_FINAL != 0 { FINAL } else { MUTABLE });
    }
    let kind = if method { Kind::Def } else { Kind::Val };
    let s = synthetic(u, owner, &m.name, kind, &flags);
    visibility::qualify(u, s, m.access);
    u.infos.insert(s, info);
    u.loaders.classfile_descriptors.insert(s, m.descriptor.clone());
    nullness::enter(u, s, &m.annotations);
    if is_deprecated(&m.annotations) {
        u.loaders.classfile_deprecated.insert(s);
    }
    if !method && m.access & ACC_ENUM != 0 {
        u.loaders.classfile_enum_fields.insert(s);
    }
    if method {
        u.set_deferred(s, m.access & ACC_ABSTRACT != 0);
    }
    if polymorphic {
        u.set_signature_polymorphic(s);
    }
    Ok(Some(s))
}

/// Determines whether `annotations` has `@java.lang.Deprecated` (dotty reads its `Deprecated`
/// attribute).
pub fn is_deprecated(annotations: &[Annotation]) -> bool {
    annotations.iter().any(|a| a.descriptor == "Ljava/lang/Deprecated;")
}
