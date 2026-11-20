// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Serializers.scala

use std::sync::Arc;

use super::{Serializer, Table};
use crate::data::DataOut;
use crate::tags::{self, prim_ref_tag, type_tag};
use crate::ty::{ArrayTypeRef, BaseTypeRef, Type, TypeRef};

/// Writes a type ref, with class names indexed in `names`.
pub fn put_type_ref(out: &mut DataOut, names: &mut Table<Arc<str>>, type_ref: &TypeRef) {
    match type_ref {
        TypeRef::Prim(p) => out.u8(prim_ref_tag(*p)),
        TypeRef::Class(c) => put_class_ref(out, names, c.as_str()),
        TypeRef::Array(a) => {
            out.u8(tags::ARRAY_TYPE_REF);
            put_array_type_ref(out, names, a);
        }
    }
}

fn put_array_type_ref(out: &mut DataOut, names: &mut Table<Arc<str>>, a: &ArrayTypeRef) {
    match &a.base {
        BaseTypeRef::Prim(p) => out.u8(prim_ref_tag(*p)),
        BaseTypeRef::Class(c) => put_class_ref(out, names, c.as_str()),
    }
    out.i32(a.dimensions);
}

fn put_class_ref(out: &mut DataOut, names: &mut Table<Arc<str>>, name: &str) {
    out.u8(tags::CLASS_REF);
    out.count(names.index_of(name, || name.into()));
}

impl Serializer {
    /// Writes a type ref.
    pub fn type_ref(&mut self, type_ref: &TypeRef) {
        put_type_ref(&mut self.out, &mut self.names, type_ref);
    }

    /// Writes an array type ref: its base and its dimensions.
    pub fn array_type_ref(&mut self, a: &ArrayTypeRef) {
        put_array_type_ref(&mut self.out, &mut self.names, a);
    }

    /// Writes a type: its tag and its class name, array type ref, closure types or record fields.
    pub fn tpe(&mut self, tpe: &Type) {
        self.out.u8(type_tag(tpe));
        match tpe {
            Type::Class { name, .. } => self.name(name.as_str()),
            Type::Array { type_ref, .. } => self.array_type_ref(type_ref),
            Type::Closure { param_types, result_type, .. } => {
                self.types(param_types);
                self.tpe(result_type);
            }
            Type::Record(fields) => {
                self.out.count(fields.len());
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

    /// Writes a count followed by the types.
    pub fn types(&mut self, types: &[Type]) {
        self.out.count(types.len());
        types.iter().for_each(|t| self.tpe(t));
    }
}
