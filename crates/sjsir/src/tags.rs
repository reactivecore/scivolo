// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Tags.scala

//! Serialization and hashing tags of trees, member defs, types and type refs.

use crate::tree::TreeKind;
use crate::ty::{PrimRef, Type};

/// Returns the tag that the serializer writes and the hasher mixes for a tree node, one per
/// node kind; `VarRef` of `this` has its own tag (`This`).
pub fn tree_tag(kind: &TreeKind) -> u8 {
    use TreeKind::*;
    match kind {
        VarDef { .. } => VAR_DEF,
        Skip => SKIP,
        Block(_) => BLOCK,
        Labeled { .. } => LABELED,
        Assign { .. } => ASSIGN,
        Return { .. } => RETURN,
        If { .. } => IF,
        LinkTimeIf { .. } => LINK_TIME_IF,
        While { .. } => WHILE,
        ForIn { .. } => FOR_IN,
        TryCatch { .. } => TRY_CATCH,
        TryFinally { .. } => TRY_FINALLY,
        Match { .. } => MATCH,
        JsAwait(_) => JS_AWAIT,
        Debugger => DEBUGGER,
        New { .. } => NEW,
        LoadModule(_) => LOAD_MODULE,
        StoreModule => STORE_MODULE,
        Select { .. } => SELECT,
        SelectStatic { .. } => SELECT_STATIC,
        SelectJsNativeMember { .. } => SELECT_JS_NATIVE_MEMBER,
        Apply { .. } => APPLY,
        ApplyStatically { .. } => APPLY_STATICALLY,
        ApplyStatic { .. } => APPLY_STATIC,
        ApplyDynamicImport { .. } => APPLY_DYNAMIC_IMPORT,
        ApplyTypedClosure { .. } => APPLY_TYPED_CLOSURE,
        NewLambda { .. } => NEW_LAMBDA,
        UnaryOp { .. } => UNARY_OP,
        BinaryOp { .. } => BINARY_OP,
        NewArray { .. } => NEW_ARRAY,
        ArrayValue { .. } => ARRAY_VALUE,
        ArraySelect { .. } => ARRAY_SELECT,
        RecordValue { .. } => RECORD_VALUE,
        RecordSelect { .. } => RECORD_SELECT,
        IsInstanceOf { .. } => IS_INSTANCE_OF,
        AsInstanceOf { .. } => AS_INSTANCE_OF,
        JsNew { .. } => JS_NEW,
        JsPrivateSelect { .. } => JS_PRIVATE_SELECT,
        JsSelect { .. } => JS_SELECT,
        JsFunctionApply { .. } => JS_FUNCTION_APPLY,
        JsMethodApply { .. } => JS_METHOD_APPLY,
        JsSuperSelect { .. } => JS_SUPER_SELECT,
        JsSuperMethodCall { .. } => JS_SUPER_METHOD_CALL,
        JsSuperConstructorCall(_) => JS_SUPER_CONSTRUCTOR_CALL,
        JsImportCall(_) => JS_IMPORT_CALL,
        JsNewTarget => JS_NEW_TARGET,
        JsImportMeta => JS_IMPORT_META,
        LoadJsConstructor(_) => LOAD_JS_CONSTRUCTOR,
        LoadJsModule(_) => LOAD_JS_MODULE,
        JsDelete { .. } => JS_DELETE,
        JsUnaryOp { .. } => JS_UNARY_OP,
        JsBinaryOp { .. } => JS_BINARY_OP,
        JsArrayConstr(_) => JS_ARRAY_CONSTR,
        JsObjectConstr(_) => JS_OBJECT_CONSTR,
        JsGlobalRef(_) => JS_GLOBAL_REF,
        JsTypeOfGlobalRef(_) => JS_TYPE_OF_GLOBAL_REF,
        Undefined => UNDEFINED,
        Null => NULL,
        BooleanLiteral(_) => BOOLEAN_LITERAL,
        CharLiteral(_) => CHAR_LITERAL,
        ByteLiteral(_) => BYTE_LITERAL,
        ShortLiteral(_) => SHORT_LITERAL,
        IntLiteral(_) => INT_LITERAL,
        LongLiteral(_) => LONG_LITERAL,
        FloatLiteral(_) => FLOAT_LITERAL,
        DoubleLiteral(_) => DOUBLE_LITERAL,
        StringLiteral(_) => STRING_LITERAL,
        ClassOf(_) => CLASS_OF,
        LinkTimeProperty { .. } => LINK_TIME_PROPERTY,
        VarRef { name, .. } if name.is_this() => THIS,
        VarRef { .. } => VAR_REF,
        Closure(_) => CLOSURE,
        CreateJsClass { .. } => CREATE_JS_CLASS,
    }
}

/// Returns the tag that the serializer writes and the hasher mixes for a type; class and array
/// types have one tag per combination of nullable and exact.
pub fn type_tag(tpe: &Type) -> u8 {
    match tpe {
        Type::Any => ANY_TYPE,
        Type::AnyNotNull => ANY_NOT_NULL_TYPE,
        Type::Nothing => NOTHING_TYPE,
        Type::Undef => UNDEF_TYPE,
        Type::Boolean => BOOLEAN_TYPE,
        Type::Char => CHAR_TYPE,
        Type::Byte => BYTE_TYPE,
        Type::Short => SHORT_TYPE,
        Type::Int => INT_TYPE,
        Type::Long => LONG_TYPE,
        Type::Float => FLOAT_TYPE,
        Type::Double => DOUBLE_TYPE,
        Type::String => STRING_TYPE,
        Type::Null => NULL_TYPE,
        Type::Void => VOID_TYPE,
        Type::Class { nullable, exact, .. } => match (exact, nullable) {
            (true, true) => EXACT_CLASS_TYPE,
            (true, false) => EXACT_NON_NULL_CLASS_TYPE,
            (false, true) => CLASS_TYPE,
            (false, false) => NON_NULL_CLASS_TYPE,
        },
        Type::Array { nullable, exact, .. } => match (exact, nullable) {
            (true, true) => EXACT_ARRAY_TYPE,
            (true, false) => EXACT_NON_NULL_ARRAY_TYPE,
            (false, true) => ARRAY_TYPE,
            (false, false) => NON_NULL_ARRAY_TYPE,
        },
        Type::Closure { nullable: true, .. } => CLOSURE_TYPE,
        Type::Closure { nullable: false, .. } => NON_NULL_CLOSURE_TYPE,
        Type::Record(_) => RECORD_TYPE,
    }
}

/// Returns the tag of a primitive type ref; [`PrimRef`] lists them in tag order.
pub fn prim_ref_tag(p: PrimRef) -> u8 {
    p as u8 + VOID_REF
}

pub const EMPTY_TREE: u8 = 1;
pub const JS_SPREAD: u8 = 2;
pub const VAR_DEF: u8 = 3;
pub const SKIP: u8 = 4;
pub const BLOCK: u8 = 5;
pub const LABELED: u8 = 6;
pub const ASSIGN: u8 = 7;
pub const RETURN: u8 = 8;
pub const IF: u8 = 9;
pub const WHILE: u8 = 10;
pub const FOR_IN: u8 = 12;
pub const TRY_CATCH: u8 = 13;
pub const TRY_FINALLY: u8 = 14;
pub const MATCH: u8 = 16;
pub const DEBUGGER: u8 = 17;
pub const NEW: u8 = 18;
pub const LOAD_MODULE: u8 = 19;
pub const STORE_MODULE: u8 = 20;
pub const SELECT: u8 = 21;
pub const SELECT_STATIC: u8 = 22;
pub const APPLY: u8 = 23;
pub const APPLY_STATICALLY: u8 = 24;
pub const APPLY_STATIC: u8 = 25;
pub const UNARY_OP: u8 = 26;
pub const BINARY_OP: u8 = 27;
pub const NEW_ARRAY: u8 = 28;
pub const ARRAY_VALUE: u8 = 29;
pub const ARRAY_SELECT: u8 = 31;
pub const RECORD_VALUE: u8 = 32;
pub const RECORD_SELECT: u8 = 33;
pub const IS_INSTANCE_OF: u8 = 34;
pub const AS_INSTANCE_OF: u8 = 35;
pub const JS_NEW: u8 = 37;
pub const JS_PRIVATE_SELECT: u8 = 38;
pub const JS_SELECT: u8 = 39;
pub const JS_FUNCTION_APPLY: u8 = 40;
pub const JS_METHOD_APPLY: u8 = 41;
pub const JS_SUPER_SELECT: u8 = 42;
pub const JS_SUPER_METHOD_CALL: u8 = 43;
pub const JS_SUPER_CONSTRUCTOR_CALL: u8 = 44;
pub const JS_IMPORT_CALL: u8 = 45;
pub const LOAD_JS_CONSTRUCTOR: u8 = 46;
pub const LOAD_JS_MODULE: u8 = 47;
pub const JS_DELETE: u8 = 48;
pub const JS_UNARY_OP: u8 = 49;
pub const JS_BINARY_OP: u8 = 50;
pub const JS_ARRAY_CONSTR: u8 = 51;
pub const JS_OBJECT_CONSTR: u8 = 52;
pub const JS_GLOBAL_REF: u8 = 53;
pub const JS_TYPE_OF_GLOBAL_REF: u8 = 54;
pub const UNDEFINED: u8 = 56;
pub const NULL: u8 = 57;
pub const BOOLEAN_LITERAL: u8 = 58;
pub const CHAR_LITERAL: u8 = 59;
pub const BYTE_LITERAL: u8 = 60;
pub const SHORT_LITERAL: u8 = 61;
pub const INT_LITERAL: u8 = 62;
pub const LONG_LITERAL: u8 = 63;
pub const FLOAT_LITERAL: u8 = 64;
pub const DOUBLE_LITERAL: u8 = 65;
pub const STRING_LITERAL: u8 = 66;
pub const CLASS_OF: u8 = 67;
pub const VAR_REF: u8 = 68;
pub const THIS: u8 = 69;
pub const CLOSURE: u8 = 70;
pub const CREATE_JS_CLASS: u8 = 71;
pub const SELECT_JS_NATIVE_MEMBER: u8 = 73;
pub const APPLY_DYNAMIC_IMPORT: u8 = 74;
pub const JS_IMPORT_META: u8 = 76;
pub const JS_NEW_TARGET: u8 = 77;
pub const LINK_TIME_PROPERTY: u8 = 80;
pub const APPLY_TYPED_CLOSURE: u8 = 81;
pub const NEW_LAMBDA: u8 = 82;
pub const JS_AWAIT: u8 = 83;
pub const LINK_TIME_IF: u8 = 84;

pub const FIELD_DEF: u8 = 1;
pub const JS_FIELD_DEF: u8 = 2;
pub const METHOD_DEF: u8 = 3;
pub const JS_METHOD_DEF: u8 = 4;
pub const JS_PROPERTY_DEF: u8 = 5;
pub const JS_NATIVE_MEMBER_DEF: u8 = 6;
pub const JS_CONSTRUCTOR_DEF: u8 = 7;

pub const TOP_LEVEL_JS_CLASS_EXPORT_DEF: u8 = 1;
pub const TOP_LEVEL_MODULE_EXPORT_DEF: u8 = 2;
pub const TOP_LEVEL_METHOD_EXPORT_DEF: u8 = 3;
pub const TOP_LEVEL_FIELD_EXPORT_DEF: u8 = 4;

pub const ANY_TYPE: u8 = 1;
pub const NOTHING_TYPE: u8 = 2;
pub const UNDEF_TYPE: u8 = 3;
pub const BOOLEAN_TYPE: u8 = 4;
pub const CHAR_TYPE: u8 = 5;
pub const BYTE_TYPE: u8 = 6;
pub const SHORT_TYPE: u8 = 7;
pub const INT_TYPE: u8 = 8;
pub const LONG_TYPE: u8 = 9;
pub const FLOAT_TYPE: u8 = 10;
pub const DOUBLE_TYPE: u8 = 11;
pub const STRING_TYPE: u8 = 12;
pub const NULL_TYPE: u8 = 13;
pub const CLASS_TYPE: u8 = 14;
pub const ARRAY_TYPE: u8 = 15;
pub const RECORD_TYPE: u8 = 16;
pub const VOID_TYPE: u8 = 17;
pub const ANY_NOT_NULL_TYPE: u8 = 18;
pub const NON_NULL_CLASS_TYPE: u8 = 19;
pub const NON_NULL_ARRAY_TYPE: u8 = 20;
pub const CLOSURE_TYPE: u8 = 21;
pub const NON_NULL_CLOSURE_TYPE: u8 = 22;
pub const EXACT_CLASS_TYPE: u8 = 23;
pub const EXACT_NON_NULL_CLASS_TYPE: u8 = 24;
pub const EXACT_ARRAY_TYPE: u8 = 25;
pub const EXACT_NON_NULL_ARRAY_TYPE: u8 = 26;

/// Tag of the first primitive type ref; the others follow in [`PrimRef`]'s order.
pub const VOID_REF: u8 = 1;
pub const CLASS_REF: u8 = 12;
pub const ARRAY_TYPE_REF: u8 = 13;

pub const JS_NATIVE_LOAD_SPEC_NONE: u8 = 0;
pub const JS_NATIVE_LOAD_SPEC_GLOBAL: u8 = 1;
pub const JS_NATIVE_LOAD_SPEC_IMPORT: u8 = 2;
pub const JS_NATIVE_LOAD_SPEC_IMPORT_WITH_GLOBAL_FALLBACK: u8 = 3;
