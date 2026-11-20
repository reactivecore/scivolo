// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Hashers.scala

use super::TreeHasher;
use crate::Error;
use crate::names::MethodName;
use crate::position::Position;
use crate::tags::{self, prim_ref_tag, type_tag};
use crate::tree::{FieldIdent, LocalIdent, MethodIdent, ParamDef, SimpleFieldIdent};
use crate::ty::{ArrayTypeRef, BaseTypeRef, OriginalName, Type, TypeRef};
use crate::utf16::Utf16String;

impl TreeHasher {
    /// Hashes a tag as a 32-bit integer.
    pub fn tag(&mut self, tag: u8) {
        self.out.i32(i32::from(tag));
    }

    /// Hashes the source, line and column of a position.
    pub fn pos(&mut self, pos: &Position) -> Result<(), Error> {
        self.out.utf(pos.source.encode_utf16())?;
        self.out.i32(pos.line);
        self.out.i32(pos.column);
        Ok(())
    }

    /// Hashes the byte length and the bytes of a name.
    pub fn name(&mut self, name: &str) {
        self.out.count(name.len());
        self.out.raw(name.as_bytes());
    }

    /// Hashes a string in modified UTF-8.
    pub fn string(&mut self, s: &Utf16String) -> Result<(), Error> {
        self.out.utf(s.units().iter().copied())
    }

    /// Hashes a presence flag, then the name if present.
    pub fn original_name(&mut self, name: &OriginalName) {
        self.out.bool(name.is_some());
        if let Some(name) = name {
            self.name(name);
        }
    }

    /// Hashes a method name: simple name, parameter and result type refs, proxy flag.
    pub fn method_name(&mut self, name: &MethodName) {
        self.name(name.simple_name.as_str());
        self.out.count(name.param_type_refs.len());
        name.param_type_refs.iter().for_each(|t| self.type_ref(t));
        self.type_ref(&name.result_type_ref);
        self.out.bool(name.is_reflective_proxy);
    }

    /// Hashes the position and the name of a local identifier.
    pub fn local_ident(&mut self, ident: &LocalIdent) -> Result<(), Error> {
        self.pos(&ident.pos)?;
        self.name(ident.name.as_str());
        Ok(())
    }

    /// Hashes the position and the simple name of a field identifier.
    pub fn simple_field_ident(&mut self, ident: &SimpleFieldIdent) -> Result<(), Error> {
        self.pos(&ident.pos)?;
        self.name(ident.name.as_str());
        Ok(())
    }

    /// Hashes the class name, the position and the simple name of a field identifier.
    pub fn field_ident(&mut self, ident: &FieldIdent) -> Result<(), Error> {
        self.name(ident.name.class_name.as_str());
        self.pos(&ident.pos)?;
        self.name(ident.name.simple_name.as_str());
        Ok(())
    }

    /// Hashes the position and the method name of a method identifier.
    pub fn method_ident(&mut self, ident: &MethodIdent) -> Result<(), Error> {
        self.pos(&ident.pos)?;
        self.method_name(&ident.name);
        Ok(())
    }

    /// Hashes a parameter definition: position, name, original name, type and mutability.
    pub fn param_def(&mut self, param: &ParamDef) -> Result<(), Error> {
        self.pos(&param.pos)?;
        self.local_ident(&param.name)?;
        self.original_name(&param.original_name);
        self.tpe(&param.ptpe);
        self.out.bool(param.mutable);
        Ok(())
    }

    /// Hashes each parameter definition.
    pub fn param_defs(&mut self, params: &[ParamDef]) -> Result<(), Error> {
        params.iter().try_for_each(|p| self.param_def(p))
    }

    /// Hashes the parameter definition if present.
    pub fn opt_param_def(&mut self, param: &Option<ParamDef>) -> Result<(), Error> {
        param.iter().try_for_each(|p| self.param_def(p))
    }

    /// Hashes a type ref: its tag and its class name or array type ref.
    pub fn type_ref(&mut self, type_ref: &TypeRef) {
        match type_ref {
            TypeRef::Prim(p) => self.tag(prim_ref_tag(*p)),
            TypeRef::Class(c) => {
                self.tag(tags::CLASS_REF);
                self.name(c.as_str());
            }
            TypeRef::Array(a) => {
                self.tag(tags::ARRAY_TYPE_REF);
                self.array_type_ref(a);
            }
        }
    }

    /// Hashes the base tag and the dimensions of an array type ref.
    pub fn array_type_ref(&mut self, a: &ArrayTypeRef) {
        match &a.base {
            BaseTypeRef::Prim(p) => self.tag(prim_ref_tag(*p)),
            BaseTypeRef::Class(c) => {
                self.tag(tags::CLASS_REF);
                self.name(c.as_str());
            }
        }
        self.out.i32(a.dimensions);
    }

    /// Hashes a type: its tag and its class name, array type ref, closure types or record fields.
    pub fn tpe(&mut self, tpe: &Type) {
        self.tag(type_tag(tpe));
        match tpe {
            Type::Class { name, .. } => self.name(name.as_str()),
            Type::Array { type_ref, .. } => self.array_type_ref(type_ref),
            Type::Closure { param_types, result_type, .. } => {
                param_types.iter().for_each(|t| self.tpe(t));
                self.tpe(result_type);
            }
            Type::Record(fields) => {
                for f in fields {
                    self.name(f.name.as_str());
                    self.original_name(&f.original_name);
                    self.tpe(&f.tpe);
                    self.out.bool(f.mutable);
                }
            }
            _ => {}
        }
    }
}
