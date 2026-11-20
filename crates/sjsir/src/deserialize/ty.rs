// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Serializers.scala

use super::Deserializer;
use crate::Error;
use crate::names::SimpleFieldName;
use crate::tags::*;
use crate::ty::{ArrayTypeRef, BaseTypeRef, PrimRef, RecordField, Type, TypeRef};

impl Deserializer<'_> {
    /// Reads a type (`readType`); a record field is read as the serializer writes it.
    pub fn tpe(&mut self) -> Result<Type, Error> {
        let tag = self.input.u8()?;
        let class = |s: &mut Self, nullable, exact| -> Result<Type, Error> {
            Ok(Type::Class { name: s.class_name()?, nullable, exact })
        };
        let array = |s: &mut Self, nullable, exact| -> Result<Type, Error> {
            Ok(Type::Array { type_ref: s.array_type_ref()?, nullable, exact })
        };
        Ok(match tag {
            ANY_TYPE => Type::Any,
            ANY_NOT_NULL_TYPE => Type::AnyNotNull,
            NOTHING_TYPE => Type::Nothing,
            UNDEF_TYPE => Type::Undef,
            BOOLEAN_TYPE => Type::Boolean,
            CHAR_TYPE => Type::Char,
            BYTE_TYPE => Type::Byte,
            SHORT_TYPE => Type::Short,
            INT_TYPE => Type::Int,
            LONG_TYPE => Type::Long,
            FLOAT_TYPE => Type::Float,
            DOUBLE_TYPE => Type::Double,
            STRING_TYPE => Type::String,
            NULL_TYPE => Type::Null,
            VOID_TYPE => Type::Void,
            CLASS_TYPE => class(self, true, false)?,
            NON_NULL_CLASS_TYPE => class(self, false, false)?,
            EXACT_CLASS_TYPE => class(self, true, true)?,
            EXACT_NON_NULL_CLASS_TYPE => class(self, false, true)?,
            ARRAY_TYPE => array(self, true, false)?,
            NON_NULL_ARRAY_TYPE => array(self, false, false)?,
            EXACT_ARRAY_TYPE => array(self, true, true)?,
            EXACT_NON_NULL_ARRAY_TYPE => array(self, false, true)?,
            CLOSURE_TYPE | NON_NULL_CLOSURE_TYPE => Type::Closure {
                param_types: self.types()?,
                result_type: Box::new(self.tpe()?),
                nullable: tag == CLOSURE_TYPE,
            },
            RECORD_TYPE => {
                Type::Record((0..self.input.count()?).map(|_| self.record_field()).collect::<Result<_, _>>()?)
            }
            _ => return Err(Error::invalid(format!("type tag {tag}"))),
        })
    }

    fn record_field(&mut self) -> Result<RecordField, Error> {
        let name = SimpleFieldName::new(self.name()?)?;
        let original_name = self.original_name()?;
        let tpe = self.tpe()?;
        Ok(RecordField { name, original_name, tpe, mutable: self.input.bool()? })
    }

    /// Reads a count followed by that many types.
    pub fn types(&mut self) -> Result<Vec<Type>, Error> {
        (0..self.input.count()?).map(|_| self.tpe()).collect()
    }

    /// Reads a type ref: primitive, class or array.
    pub fn type_ref(&mut self) -> Result<TypeRef, Error> {
        Ok(match self.base_type_ref()? {
            Some(BaseTypeRef::Prim(p)) => TypeRef::Prim(p),
            Some(BaseTypeRef::Class(c)) => TypeRef::Class(c),
            None => TypeRef::Array(self.array_type_ref()?),
        })
    }

    /// Reads an array type ref: its base and its dimensions; refuses an array as base.
    pub fn array_type_ref(&mut self) -> Result<ArrayTypeRef, Error> {
        let base = self.base_type_ref()?;
        let base = base.ok_or_else(|| Error::invalid("array type ref as an array's base"))?;
        Ok(ArrayTypeRef { base, dimensions: self.input.i32()? })
    }

    /// Reads a type ref tag and a class name; `None` for the array tag.
    fn base_type_ref(&mut self) -> Result<Option<BaseTypeRef>, Error> {
        const PRIMS: [PrimRef; 11] = [
            PrimRef::Void,
            PrimRef::Boolean,
            PrimRef::Char,
            PrimRef::Byte,
            PrimRef::Short,
            PrimRef::Int,
            PrimRef::Long,
            PrimRef::Float,
            PrimRef::Double,
            PrimRef::Null,
            PrimRef::Nothing,
        ];
        let tag = self.input.u8()?;
        Ok(match tag {
            CLASS_REF => Some(BaseTypeRef::Class(self.class_name()?)),
            ARRAY_TYPE_REF => None,
            _ => {
                let prim = usize::from(tag).checked_sub(usize::from(VOID_REF));
                let prim = prim.and_then(|i| PRIMS.get(i).copied());
                Some(BaseTypeRef::Prim(prim.ok_or_else(|| Error::invalid(format!("type ref tag {tag}")))?))
            }
        })
    }
}
