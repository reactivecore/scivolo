// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala
//   compiler/src/dotty/tools/dotc/semanticdb/TypeOps.scala

use crate::semanticdb::proto::Message;
use crate::semanticdb::types::SemanticTypes;
use tasty::defn::{ERASED_PARAM, INLINE_PARAM};
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// The case of a `Signature` that is a `ValueSignature`.
const VALUE_SIGNATURE: u32 = 4;

/// The field of the type of a `ValueSignature`.
const VALUE_TYPE: u32 = 1;

/// The parts of a `SymbolInformation` that hold types.
#[derive(Default)]
pub struct TypedParts {
    pub signature: Option<Message>,
    pub annotations: Vec<Message>,
}

impl TypedParts {
    /// Translates the signature of `sym` if it is a value or parameter whose type is no method
    /// or type bounds, and the annotations whose trees have the types `annotations`, in that
    /// order; leaves out a signature or an annotation whose type `SemanticTypes` refuses
    /// (dotty's `symbolInfo` with `toSemanticSig` only for a `ValueSignature`).
    pub fn of(types: &mut SemanticTypes, sym: SymbolId, annotations: &[TypeId]) -> TypedParts {
        let signature = value_signature(types, sym);
        let annotations = annotations.iter().filter_map(|&t| types.annotation_of_type(t).ok()).collect();
        TypedParts { signature, annotations }
    }
}

/// Translates the `ValueSignature` of `sym` if it is a value or a parameter, not an object,
/// whose type is no method or type bounds and is translated.
fn value_signature(types: &mut SemanticTypes, sym: SymbolId) -> Option<Message> {
    let u = &mut *types.u;
    if !matches!(u.symbol(sym).kind, Kind::Val | Kind::Param) || u.is_module(sym) {
        return None;
    }
    let info = method_param_type(u, sym).unwrap_or_else(|| u.info(sym));
    if matches!(u.ty(info), Type::Method { .. } | Type::Poly { .. } | Type::Bounds(..) | Type::Alias(_)) {
        return None;
    }
    let tpe = types.translate(info).ok()?;
    let mut value = Message::default();
    value.optional(VALUE_TYPE, tpe.as_ref());
    let mut out = Message::default();
    out.message(VALUE_SIGNATURE, &value);
    Some(out)
}

/// Determines the type of parameter `param` in its method's type, which keeps a repeated
/// parameter's `T*`, without the `@InlineParam` and `@ErasedParam` the method type adds; `None`
/// for another symbol.
fn method_param_type(u: &mut Universe, param: SymbolId) -> Option<TypeId> {
    let t = method_param_type_annotated(u, param)?;
    let Some(result) = u.by_name(t) else { return Some(without_param_annotations(u, t)) };
    let result = without_param_annotations(u, result);
    Some(u.intern_type(Type::ByName(result)))
}

/// Strips the `@InlineParam` and `@ErasedParam` annotations of parameter type `t`.
fn without_param_annotations(u: &mut Universe, mut t: TypeId) -> TypeId {
    while let Some((inner, annot)) = u.annotated(t) {
        if !u.is_class_named(annot, INLINE_PARAM) && !u.is_class_named(annot, ERASED_PARAM) {
            break;
        }
        t = inner;
    }
    t
}

/// Determines the type of parameter `param` in its method's type, as the method type has it.
fn method_param_type_annotated(u: &mut Universe, param: SymbolId) -> Option<TypeId> {
    let s = u.symbol(param);
    let (name, owner) = (s.name.clone(), s.owner?);
    if s.kind != Kind::Param || u.symbol(owner).kind != Kind::Def {
        return None;
    }
    let mut t = u.info(owner);
    loop {
        let (params, result) = match *u.ty(t) {
            Type::Method { params, result, .. } | Type::Poly { params, result, .. } => (params, result),
            _ => return None,
        };
        let found = u.params_of(params).iter().find(|&&(n, _)| u.name(n) == name);
        if let (Type::Method { .. }, Some(&(_, ty))) = (u.ty(t), found) {
            return Some(ty);
        }
        t = result;
    }
}
