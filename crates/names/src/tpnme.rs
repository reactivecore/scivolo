// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/StdNames.scala
//! The names of well-known types, and of the objects beside them (dotty's `tpnme`).

/// The name of type `Boolean`.
pub const BOOLEAN: &str = "Boolean";
/// The name of type `Char`.
pub const CHAR: &str = "Char";
/// The name of type `Byte`.
pub const BYTE: &str = "Byte";
/// The name of type `Short`.
pub const SHORT: &str = "Short";
/// The name of type `Int`.
pub const INT: &str = "Int";
/// The name of type `Long`.
pub const LONG: &str = "Long";
/// The name of type `Float`.
pub const FLOAT: &str = "Float";
/// The name of type `Double`.
pub const DOUBLE: &str = "Double";
/// The name of type `Unit`.
pub const UNIT: &str = "Unit";
/// The name of type `Any`.
pub const ANY: &str = "Any";
/// The name of type `AnyVal`.
pub const ANY_VAL: &str = "AnyVal";
/// The name of type `AnyRef`.
pub const ANY_REF: &str = "AnyRef";
/// The name of type `AnyKind`.
pub const ANY_KIND: &str = "AnyKind";
/// The name of type `Matchable`.
pub const MATCHABLE: &str = "Matchable";
/// The name of type `Nothing`.
pub const NOTHING: &str = "Nothing";
/// The name of type `Null`.
pub const NULL: &str = "Null";
/// The name of type `Singleton`.
pub const SINGLETON: &str = "Singleton";
/// The name of type `Object`.
pub const OBJECT: &str = "Object";
/// The name of type `String`.
pub const STRING: &str = "String";
/// The name of type `Class`.
pub const CLASS: &str = "Class";
/// The name of type `Comparable`.
pub const COMPARABLE: &str = "Comparable";
/// The name of type `Throwable`.
pub const THROWABLE: &str = "Throwable";
/// The name of type `Array`.
pub const ARRAY: &str = "Array";
/// The name of the object whose members every file sees.
pub const PREDEF: &str = "Predef";
/// The prefix of the function classes `Function0`, `Function1`, ….
pub const FUNCTION: &str = "Function";
/// The prefix of the context function classes `ContextFunction1`, ….
pub const CONTEXT_FUNCTION: &str = "ContextFunction";
/// The name of type `PolyFunction`.
pub const POLY_FUNCTION: &str = "PolyFunction";
/// The name of the type of all tuples, and the prefix of the tuple classes `Tuple1`, `Tuple2`, ….
pub const TUPLE: &str = "Tuple";
/// The name of the empty tuple.
pub const EMPTY_TUPLE: &str = "EmptyTuple";
/// The name of type `NonEmptyTuple`.
pub const NON_EMPTY_TUPLE: &str = "NonEmptyTuple";
/// The name of type `TupleXXL`.
pub const TUPLE_XXL: &str = "TupleXXL";
/// The name of type `Product`.
pub const PRODUCT: &str = "Product";
/// The name of type `Serializable`.
pub const SERIALIZABLE: &str = "Serializable";
/// The name of the object of the mirrors.
pub const MIRROR: &str = "Mirror";
/// The name of type `Sum`.
pub const SUM: &str = "Sum";
/// The name of type `Enum`.
pub const ENUM: &str = "Enum";
/// The name of type `Annotation`.
pub const ANNOTATION: &str = "Annotation";
/// The name of the empty list.
pub const NIL: &str = "Nil";
/// The name of type `Some`.
pub const SOME: &str = "Some";
/// The name of type `Option`.
pub const OPTION: &str = "Option";
/// The name of type member `MirroredMonoType`.
pub const MIRRORED_MONO_TYPE: &str = "MirroredMonoType";
/// The name of type member `MirroredType`.
pub const MIRRORED_TYPE: &str = "MirroredType";
/// The name of type member `MirroredLabel`.
pub const MIRRORED_LABEL: &str = "MirroredLabel";
/// The name of type member `MirroredElemTypes`.
pub const MIRRORED_ELEM_TYPES: &str = "MirroredElemTypes";
/// The name of type member `MirroredElemLabels`.
pub const MIRRORED_ELEM_LABELS: &str = "MirroredElemLabels";
/// The name of type `StringContext`.
pub const STRING_CONTEXT: &str = "StringContext";
/// The name of type `Expr`.
pub const EXPR: &str = "Expr";
