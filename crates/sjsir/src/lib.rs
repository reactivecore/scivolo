//! Scala.js IR (`.sjsir`) for IR version 1.22: the tree model, its serializer, deserializer and
//! hasher, ported from Scala.js 1.22.0's `org.scalajs.ir`.

mod block;
mod class_def;
mod data;
mod deserialize;
mod error;
mod flags;
mod hash;
mod names;
mod ops;
mod position;
mod serialize;
mod tags;
mod tree;
mod tree_type;
mod ty;
mod utf16;
mod version;

pub use class_def::{
    AnyFieldDef, ClassDef, FieldDef, JsConstructorBody, JsConstructorDef, JsFieldDef, JsGlobalSpec,
    JsImportSpec, JsMethodDef, JsMethodPropDef, JsNativeLoadSpec, JsNativeMemberDef, JsPropertyDef,
    MethodDef, TopLevelExportDef, TopLevelExportKind,
};
pub use deserialize::deserialize;
pub use error::Error;
pub use flags::{ApplyFlags, ClassKind, ClosureFlags, MemberFlags, MemberNamespace, OptimizerHints};
pub use hash::{
    hash_class_def, hash_js_constructor_def, hash_js_method_def, hash_js_property_def, hash_method_def,
    hash_top_level_export_def,
};
pub use names::{
    BOXED_STRING_CLASS, CLASS_CLASS, ClassName, FieldName, LabelName, LocalName, MethodName, OBJECT_CLASS,
    SimpleFieldName, SimpleMethodName, THROWABLE_CLASS,
};
pub use ops::{BinaryOp, JsBinaryOp, JsUnaryOp, UnaryOp};
pub use position::Position;
pub use serialize::serialize;
pub use tree::{
    ClassIdent, Closure, FieldIdent, LocalIdent, MatchCase, MethodIdent, NewLambdaDescriptor, ParamDef,
    SimpleFieldIdent, Tree, TreeKind, TreeOrJsSpread,
};
pub use ty::{ArrayTypeRef, BaseTypeRef, OriginalName, PrimRef, RecordField, Type, TypeRef};
pub use utf16::Utf16String;
pub use version::{HASH_LEN, Version};

/// The magic number that starts every `.sjsir` file: `CA FE` and `JS` in ASCII.
pub const IR_MAGIC: i32 = 0xcafe4a53_u32 as i32;

/// The IR version this crate writes and reads.
pub const IR_VERSION: &str = "1.22";
