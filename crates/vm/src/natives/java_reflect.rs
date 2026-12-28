//! The natives of `scivolo.Reflection` in the overlay, which back `Class.getMethod`
//! and `java.lang.reflect.Method`: a method is the number of its `GlobalId`.

use super::NativeFn;
use crate::class::ClassId;
use crate::interp::Flow;
use crate::layout::{ARRAY_HEADER, ARRAY_LENGTH};
use crate::{Gap, Vm, heap};
use nir::{Attr, DefnKind, GlobalId, Type, TypeId, demangle};

const REFLECTION: &str = "scivolo.Reflection$";

/// The scope suffix of a public instance method's signature.
const PUBLIC: &str = "EO";

/// The scope suffix of a public static method's signature.
const PUBLIC_STATIC: &str = "Eo";

pub fn method(owner: &str, sig: &str) -> Option<NativeFn> {
    if owner != REFLECTION {
        return None;
    }
    let f: NativeFn = match sig {
        "D4findL15java.lang.ClassL16java.lang.StringLAL15java.lang.Class_iEO" => find,
        "D10returnTypeiL15java.lang.ClassEO" => |vm, args| {
            let (_, ret) = signature(vm, method_id(args[1]))?;
            let cls = class_of_nir_type(vm, ret)?;
            Ok(vm.class(cls).rtti as u64)
        },
        "D14declaringClassiL15java.lang.ClassEO" => |vm, args| {
            let owner = vm.world.owner(method_id(args[1]));
            let cls = vm.link(owner)?;
            Ok(vm.class(cls).rtti as u64)
        },
        "D8isStaticizEO" => |vm, args| Ok(is_static(vm, method_id(args[1])) as u64),
        "D9modifiersiiEO" => |vm, args| Ok(modifiers(vm, method_id(args[1]))? as u32 as u64),
        "D6invokeiL16java.lang.ObjectLAL16java.lang.Object_L16java.lang.ObjectEO" => invoke,
        _ => return super::java_fields::method(sig),
    };
    Some(f)
}

fn method_id(arg: u64) -> GlobalId {
    GlobalId(arg as u32)
}

fn is_static(vm: &Vm, m: GlobalId) -> bool {
    vm.world.pool.member_sig(m).is_some_and(|s| s.ends_with(PUBLIC_STATIC))
}

/// `java.lang.reflect.Modifier.PUBLIC`.
const MODIFIER_PUBLIC: i32 = 0x1;
/// `java.lang.reflect.Modifier.STATIC`.
const MODIFIER_STATIC: i32 = 0x8;
/// `java.lang.reflect.Modifier.FINAL`.
const MODIFIER_FINAL: i32 = 0x10;
/// `java.lang.reflect.Modifier.ABSTRACT`.
const MODIFIER_ABSTRACT: i32 = 0x400;
/// The bit `modifiers` sets for a default method of an interface, outside the JVM's modifiers.
const DEFAULT_METHOD: i32 = 0x10000;

/// The packages of javalib's classes, whose methods' JVM modifiers and fields the NIR does not
/// hold.
pub const JDK_PACKAGES: [&str; 3] = ["java.", "javax.", "scala.scalanative."];

/// Determines the JVM modifiers of public method `m`, `DEFAULT_METHOD` for a trait's method with
/// a body; `-1` for a method of a JDK class or a final method of a final class or object (all
/// final in the NIR, on the JVM only the ones declared `final`).
fn modifiers(vm: &mut Vm, m: GlobalId) -> Flow<i32> {
    let owner = vm.world.owner(m);
    if JDK_PACKAGES.iter().any(|p| vm.world.pool.top_name(owner).starts_with(p)) {
        return Ok(-1);
    }

    let (defn, class) = (vm.world.defn(m)?, vm.world.defn(owner)?);
    let is_final = |attrs: &[Attr]| attrs.iter().any(|a| matches!(a, Attr::Final));
    if is_final(&defn.attrs) && is_final(&class.attrs) {
        return Ok(-1);
    }

    let mut bits = MODIFIER_PUBLIC;
    if is_static(vm, m) {
        bits |= MODIFIER_STATIC;
    } else if matches!(defn.kind, DefnKind::Declare { .. }) {
        bits |= MODIFIER_ABSTRACT;
    } else if matches!(class.kind, DefnKind::Trait { .. }) {
        bits |= DEFAULT_METHOD;
    }
    if is_final(&defn.attrs) {
        bits |= MODIFIER_FINAL;
    }
    Ok(bits)
}

/// The references in the object array at `arr`.
fn refs(arr: usize) -> Vec<u64> {
    let len: i32 = heap::read(arr + ARRAY_LENGTH);
    (0..len as usize).map(|i| heap::read(arr + ARRAY_HEADER as usize + 8 * i)).collect()
}

/// The parameter types of method `m`, without its receiver, and its result type.
fn signature(vm: &mut Vm, m: GlobalId) -> Flow<(Vec<TypeId>, TypeId)> {
    let defn = vm.world.defn(m)?;
    let (DefnKind::Define { ty, .. } | DefnKind::Declare { ty }) = defn.kind else {
        return Err(vm.gap(Gap::MethodWithoutFunctionType).into());
    };
    let Type::Function(mut params, ret) = vm.world.pool.ty(ty).clone() else {
        return Err(vm.gap(Gap::MethodWithoutFunctionType).into());
    };
    if !is_static(vm, m) && !params.is_empty() {
        params.remove(0);
    }
    Ok((params, ret))
}

/// The class `Class` objects stand for of values of NIR type `ty`: a primitive class for a
/// primitive type, as `classOf` gives it.
fn class_of_nir_type(vm: &mut Vm, ty: TypeId) -> Flow<ClassId> {
    let primitive = match vm.world.pool.ty(ty) {
        Type::Bool => "PrimitiveBoolean",
        Type::Char => "PrimitiveChar",
        Type::Byte => "PrimitiveByte",
        Type::Short => "PrimitiveShort",
        Type::Int => "PrimitiveInt",
        Type::Long => "PrimitiveLong",
        Type::Float => "PrimitiveFloat",
        Type::Double => "PrimitiveDouble",
        Type::Unit => "PrimitiveUnit",
        Type::Size => "RawSize",
        Type::Ptr => "RawPtr",
        Type::Nothing => return Ok(vm.link_top("scala.runtime.Nothing$")?),
        Type::Null => return Ok(vm.link_top("scala.runtime.Null$")?),
        _ => match vm.class_of_type(ty)? {
            Some(cls) => return Ok(cls),
            None => return Err(vm.gap(Gap::NonClassTypeTest).into()),
        },
    };
    Ok(vm.link_top(&format!("scala.scalanative.runtime.{primitive}"))?)
}

/// `find(cls, name, params)`: the first public method `name` with parameter classes `params`
/// in `cls`'s lookup order, of those in one class the one with the most specific result
/// (`Class.getMethod`); `-1` if there is none.
fn find(vm: &mut Vm, args: &[u64]) -> Flow {
    let cls = vm.class_of_rtti(args[1] as usize);
    let name = vm.read_string(args[2] as usize)?;
    let wanted: Vec<ClassId> = refs(args[3] as usize).iter().map(|&c| vm.class_of_rtti(c as usize)).collect();
    for id in vm.lookup_order(cls) {
        let owner = vm.class(id).name;
        let mut best: Option<(GlobalId, ClassId)> = None;
        for m in vm.world.members(owner)?.to_vec() {
            let sig = vm.world.pool.member_sig(m).unwrap_or_default();
            let public = sig.ends_with(PUBLIC) || sig.ends_with(PUBLIC_STATIC);
            if !public || demangle::method_name(sig).as_deref() != Some(name.as_str()) {
                continue;
            }
            let (params, ret) = signature(vm, m)?;
            if params.len() != wanted.len() {
                continue;
            }
            let mut classes = Vec::with_capacity(params.len());
            for p in params {
                classes.push(class_of_nir_type(vm, p)?);
            }
            let ret = class_of_nir_type(vm, ret)?;
            if classes == wanted && best.is_none_or(|(_, r)| vm.is_subclass(ret, r)) {
                best = Some((m, ret));
            }
        }
        if let Some((m, _)) = best {
            return Ok(m.0 as u64);
        }
    }
    Ok(u32::MAX as u64)
}

/// `invoke(m, obj, args)`: calls method `m` on `obj` (none if static), dispatched on `obj`'s
/// class, with `args` unboxed to its parameter types; its result boxed, `null` if it is `Unit`.
fn invoke(vm: &mut Vm, args: &[u64]) -> Flow {
    let m = method_id(args[1]);
    let (params, ret) = signature(vm, m)?;
    let mut values = Vec::with_capacity(params.len() + 1);
    let target = if is_static(vm, m) {
        vm.func(m)?
    } else {
        values.push(args[2]);
        let sig = match *vm.world.pool.global(m) {
            nir::Global::Member(_, sig) => sig,
            _ => return Err(vm.gap(Gap::MethodWithoutFunctionType).into()),
        };
        vm.virtual_method(args[2] as usize, sig)?
    };
    for (&p, a) in params.iter().zip(refs(args[3] as usize)) {
        values.push(vm.boxing_of(p, a, false)?);
    }
    let result = vm.call(target, &values)?;
    match vm.world.pool.ty(ret) {
        Type::Unit => Ok(0),
        _ => vm.boxing_of(ret, result, true),
    }
}
