// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Types.scala

use std::sync::Arc;

use crate::names::{ClassName, SimpleFieldName};

/// The type of an IR term.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Type {
    Any,
    AnyNotNull,
    Nothing,
    Undef,
    Boolean,
    Char,
    Byte,
    Short,
    Int,
    Long,
    Float,
    Double,
    /// The non-null `java.lang.String`.
    String,
    Null,
    Void,
    /// Instances of `name` (only of `name` itself if `exact`), and `null` if `nullable`.
    Class {
        name: ClassName,
        nullable: bool,
        exact: bool,
    },
    Array {
        type_ref: ArrayTypeRef,
        nullable: bool,
        exact: bool,
    },
    /// The type of a typed closure.
    Closure {
        param_types: Vec<Type>,
        result_type: Box<Type>,
        nullable: bool,
    },
    /// A record of the optimizer; the compiler never emits it.
    Record(Vec<RecordField>),
}

/// A field of a [`Type::Record`].
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct RecordField {
    pub name: SimpleFieldName,
    pub original_name: OriginalName,
    pub tpe: Type,
    pub mutable: bool,
}

/// The name a definition had in the source, when it differs from its IR name.
pub type OriginalName = Option<Arc<str>>;

/// A primitive type reference, as in a JVM descriptor.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PrimRef {
    Void,
    Boolean,
    Char,
    Byte,
    Short,
    Int,
    Long,
    Float,
    Double,
    Null,
    Nothing,
}

/// The element type of an array type reference.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum BaseTypeRef {
    Prim(PrimRef),
    Class(ClassName),
}

/// An array type reference: `base` with `dimensions` levels of arrays.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ArrayTypeRef {
    pub base: BaseTypeRef,
    pub dimensions: i32,
}

/// A type as the JVM sees it: in method signatures, `classOf` and array element types.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum TypeRef {
    Prim(PrimRef),
    Class(ClassName),
    Array(ArrayTypeRef),
}

impl PrimRef {
    /// Returns the character of the primitive in a method signature, such as `I` for `int`.
    pub fn char_code(self) -> char {
        match self {
            PrimRef::Void => 'V',
            PrimRef::Boolean => 'Z',
            PrimRef::Char => 'C',
            PrimRef::Byte => 'B',
            PrimRef::Short => 'S',
            PrimRef::Int => 'I',
            PrimRef::Long => 'J',
            PrimRef::Float => 'F',
            PrimRef::Double => 'D',
            PrimRef::Null => 'N',
            PrimRef::Nothing => 'E',
        }
    }
}

impl TypeRef {
    /// Refers to the primitive type `void`.
    pub const VOID: TypeRef = TypeRef::Prim(PrimRef::Void);

    /// Appends the signature encoding: `I`, `Ljava.lang.Object`, `[I`.
    pub fn encode_into(&self, out: &mut String) {
        match self {
            TypeRef::Prim(p) => out.push(p.char_code()),
            TypeRef::Class(c) => {
                out.push('L');
                out.push_str(c.as_str());
            }
            TypeRef::Array(a) => {
                for _ in 0..a.dimensions {
                    out.push('[');
                }
                match &a.base {
                    BaseTypeRef::Prim(p) => out.push(p.char_code()),
                    BaseTypeRef::Class(c) => {
                        out.push('L');
                        out.push_str(c.as_str());
                    }
                }
            }
        }
    }
}

impl Type {
    /// Tells whether `null` is a value of this type.
    pub fn is_nullable(&self) -> bool {
        match self {
            Type::Any | Type::Null => true,
            Type::Class { nullable, .. } | Type::Array { nullable, .. } => *nullable,
            Type::Closure { nullable, .. } => *nullable,
            _ => false,
        }
    }

    /// Returns the type of the same values except `null`; `void` stays `void`.
    pub fn to_non_nullable(&self) -> Type {
        match self {
            Type::Null => Type::Nothing,
            Type::Any => Type::AnyNotNull,
            Type::Class { name, exact, .. } => {
                Type::Class { name: name.clone(), nullable: false, exact: *exact }
            }
            Type::Array { type_ref, exact, .. } => {
                Type::Array { type_ref: type_ref.clone(), nullable: false, exact: *exact }
            }
            Type::Closure { param_types, result_type, .. } => Type::Closure {
                param_types: param_types.clone(),
                result_type: result_type.clone(),
                nullable: false,
            },
            other => other.clone(),
        }
    }
}
