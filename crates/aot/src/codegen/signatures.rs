//! NIR types as Cranelift types and C signatures.

use super::Decls;
use crate::R;
use cranelift_codegen::ir::{AbiParam, Signature, types};
use nir::{Pool, Type, TypeId};

impl Decls {
    pub fn signature(&self, pool: &Pool, ty: TypeId) -> R<Signature> {
        let Type::Function(params, ret) = pool.ty(ty) else { return Err("not a function type".into()) };
        let mut sig = Signature::new(self.call_conv);
        for &p in params {
            sig.params.extend(self.abi_params(pool, p)?);
        }
        if !matches!(pool.ty(*ret), Type::Unit | Type::Nothing) {
            sig.returns.extend(self.abi_params(pool, *ret)?);
        }
        Ok(sig)
    }

    /// A parameter or result of NIR type `t`: bytes and shorts sign-extended, booleans and
    /// chars zero-extended, as C expects them.
    pub fn abi_param(&self, pool: &Pool, t: TypeId) -> R<AbiParam> {
        let param = AbiParam::new(self.value_type(pool, t)?);
        Ok(match pool.ty(t) {
            Type::Byte | Type::Short => param.sext(),
            Type::Bool | Type::Char => param.uext(),
            _ => param,
        })
    }

    /// The Cranelift type of NIR values of type `t`.
    pub fn value_type(&self, pool: &Pool, t: TypeId) -> R<types::Type> {
        Ok(match pool.ty(t) {
            Type::Bool | Type::Byte | Type::Unit | Type::Nothing => types::I8,
            Type::Char | Type::Short => types::I16,
            Type::Int => types::I32,
            Type::Long => types::I64,
            Type::Size | Type::Ptr | Type::Null | Type::Virtual => self.ptr,
            Type::Array { .. } | Type::Ref { .. } | Type::Var(_) | Type::Function(..) => self.ptr,
            Type::Float => types::F32,
            Type::Double => types::F64,
            t => return Err(format!("value type {t:?}")),
        })
    }
}
