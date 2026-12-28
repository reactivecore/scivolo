//! Decodes TASTy files (header, name table, sections, the ASTs section into a node arena) and
//! models a library's symbols and types from them.
#![allow(non_upper_case_globals)]

pub mod approx;
mod comments;
mod cursor;
mod erasure;
mod file;
mod gadt;
mod library;
mod names;
mod positions;
mod print;
mod shared;
mod shared_map;
mod subtype;
mod symbols;
pub mod tags;
mod tree;
mod types;
mod view;
pub mod write;

pub use erasure::{ARRAY_OF_ITSELF, Erased, ParamSig as ErasedParamSig};
pub use gadt::{Entry as GadtEntry, GadtChanges, GadtConstraint, Registered, Unification};
pub use positions::{TastySpan, decode_positions, line_sizes};
pub use subtype::{
    Changes, GadtSymbols, Mark, MatchTypeRules, NoVars, NullMode, SUBTYPES_TOO_DEEP, StuckCase, TypeVars,
};
pub use symbols::{
    ANY, BETAS_TOO_DEEP, BodyInfo, ClassOrigin, Counters, Defn, Error as LoadError, FileId, Flags,
    JavaClassAccess, JavaSources, Kind, MAX_IMPLEMENTED_ARITY, Modes, NEWER_API, NEWER_PARENTS, NOTHING,
    NameKind, NestedClass, NewerApi, OpaqueView, PACKAGE_TABLE, PackageFiles, Place, ProfileRow, Retention,
    SYMBOL_TABLE_VERSION, SourceAnnotation, SourceArg, SourceLanguage, Symbol, SymbolId, SymbolView,
    Universe, WrittenSignatures, WrittenType, decode, defined_name, defined_nested_name, defn,
    descriptor_erasure, encode, is_package_object_name, jdk_type_param, module_class_name, module_name,
    package_table, package_table_version, symbol_table,
};
pub use types::{
    ALIASES_TOO_DEEP, AnnotationTree, Binder, Binding, HeldAnnotation, Highlight, MAX_STEPS, NO_TYPE,
    NO_TYPE_STRUCTURE, NameId, ParamList, Type, TypeId, TypeList, Types, VarId, escape, param_tree_clauses,
    reference_nodes,
};

pub use cursor::{Cursor, Error, Result};
pub use file::{Attribute, Header, Section, Tasty, attribute_name};
pub use names::{Name, NameRef, Names, ParamSig, TARGET_MARK};
pub use print::dump;
pub use tree::{Ast, Node, NodeId, ref_addr};
pub use view::{Const, Parts, View, constant, view};
