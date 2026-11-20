// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Trees.scala
//   ir/shared/src/main/scala/org/scalajs/ir/EntryPointsInfo.scala

use crate::flags::{ClassKind, MemberFlags, MemberNamespace, OptimizerHints};
use crate::position::Position;
use crate::tree::{ClassIdent, FieldIdent, MethodIdent, ParamDef, Tree};
use crate::ty::{OriginalName, Type};
use crate::utf16::Utf16String;
use crate::version::Version;

/// A class, module class, interface or JS type: the content of one `.sjsir` file.
#[derive(Clone, PartialEq, Debug)]
pub struct ClassDef {
    pub name: ClassIdent,
    pub original_name: OriginalName,
    pub kind: ClassKind,
    /// The captures of a nested JS class; `None` for every other class.
    pub js_class_captures: Option<Vec<ParamDef>>,
    pub super_class: Option<ClassIdent>,
    pub interfaces: Vec<ClassIdent>,
    /// The expression giving the JS super class of a JS class, if not the `super_class`.
    pub js_super_class: Option<Tree>,
    pub js_native_load_spec: Option<JsNativeLoadSpec>,
    pub fields: Vec<AnyFieldDef>,
    pub methods: Vec<MethodDef>,
    pub js_constructor: Option<JsConstructorDef>,
    pub js_method_props: Vec<JsMethodPropDef>,
    pub js_native_members: Vec<JsNativeMemberDef>,
    pub top_level_export_defs: Vec<TopLevelExportDef>,
    pub optimizer_hints: OptimizerHints,
    pub pos: Position,
}

/// A Scala field or a JS field.
#[derive(Clone, PartialEq, Debug)]
pub enum AnyFieldDef {
    Field(FieldDef),
    JsField(JsFieldDef),
}

/// A field; the class of its name is the enclosing class.
#[derive(Clone, PartialEq, Debug)]
pub struct FieldDef {
    pub flags: MemberFlags,
    pub name: FieldIdent,
    pub original_name: OriginalName,
    pub ftpe: Type,
    pub pos: Position,
}

/// A field of a JS class, named by a tree.
#[derive(Clone, PartialEq, Debug)]
pub struct JsFieldDef {
    pub flags: MemberFlags,
    pub name: Tree,
    pub ftpe: Type,
    pub pos: Position,
}

/// A method; abstract if it has no body.
#[derive(Clone, PartialEq, Debug)]
pub struct MethodDef {
    pub flags: MemberFlags,
    pub name: MethodIdent,
    pub original_name: OriginalName,
    pub args: Vec<ParamDef>,
    pub result_type: Type,
    pub body: Option<Tree>,
    pub optimizer_hints: OptimizerHints,
    pub version: Version,
    pub pos: Position,
}

/// The constructor of a non-native JS class.
#[derive(Clone, PartialEq, Debug)]
pub struct JsConstructorDef {
    pub flags: MemberFlags,
    pub args: Vec<ParamDef>,
    pub rest_param: Option<ParamDef>,
    pub body: JsConstructorBody,
    pub optimizer_hints: OptimizerHints,
    pub version: Version,
    pub pos: Position,
}

/// The body of a JS constructor, split around its super constructor call.
#[derive(Clone, PartialEq, Debug)]
pub struct JsConstructorBody {
    pub before_super: Vec<Tree>,
    /// A [`crate::TreeKind::JsSuperConstructorCall`].
    pub super_call: Tree,
    pub after_super: Vec<Tree>,
    pub pos: Position,
}

/// A JS method or a JS property.
#[derive(Clone, PartialEq, Debug)]
pub enum JsMethodPropDef {
    Method(JsMethodDef),
    Property(JsPropertyDef),
}

/// A method of a JS class or an exported method, named by a tree.
#[derive(Clone, PartialEq, Debug)]
pub struct JsMethodDef {
    pub flags: MemberFlags,
    pub name: Tree,
    pub args: Vec<ParamDef>,
    pub rest_param: Option<ParamDef>,
    pub body: Tree,
    pub optimizer_hints: OptimizerHints,
    pub version: Version,
    pub pos: Position,
}

/// A JS property with an optional getter and an optional setter.
#[derive(Clone, PartialEq, Debug)]
pub struct JsPropertyDef {
    pub flags: MemberFlags,
    pub name: Tree,
    pub getter_body: Option<Tree>,
    pub setter_arg_and_body: Option<(ParamDef, Tree)>,
    pub version: Version,
    pub pos: Position,
}

/// A member of a native JS object loaded from JS.
#[derive(Clone, PartialEq, Debug)]
pub struct JsNativeMemberDef {
    pub flags: MemberFlags,
    pub name: MethodIdent,
    pub js_native_load_spec: JsNativeLoadSpec,
    pub pos: Position,
}

/// A top-level export of the class or of one of its members.
#[derive(Clone, PartialEq, Debug)]
pub struct TopLevelExportDef {
    pub module_id: Utf16String,
    pub kind: TopLevelExportKind,
    pub pos: Position,
}

/// What a [`TopLevelExportDef`] exports.
#[derive(Clone, PartialEq, Debug)]
pub enum TopLevelExportKind {
    JsClass {
        export_name: Utf16String,
    },
    Module {
        export_name: Utf16String,
    },
    /// An exported static method; its name is a string literal.
    Method(Box<JsMethodDef>),
    Field {
        export_name: Utf16String,
        field: FieldIdent,
    },
}

/// Where a native JS class or member is loaded from.
#[derive(Clone, PartialEq, Debug)]
pub enum JsNativeLoadSpec {
    Global(JsGlobalSpec),
    Import(JsImportSpec),
    /// An import when linking with modules, a global otherwise.
    ImportWithGlobalFallback(JsImportSpec, JsGlobalSpec),
}

/// A global variable and a property path from it.
#[derive(Clone, PartialEq, Debug)]
pub struct JsGlobalSpec {
    pub global_ref: Utf16String,
    pub path: Vec<Utf16String>,
}

/// An ES module and a property path from its namespace object.
#[derive(Clone, PartialEq, Debug)]
pub struct JsImportSpec {
    pub module: Utf16String,
    pub path: Vec<Utf16String>,
}

impl ClassDef {
    /// Tells whether the class is an entry point: it has a top-level export or a static
    /// initializer (`EntryPointsInfo.forClassDef`).
    pub fn has_entry_point(&self) -> bool {
        !self.top_level_export_defs.is_empty()
            || self.methods.iter().any(|m| {
                m.flags.namespace() == Some(MemberNamespace::StaticConstructor)
                    && m.name.name.simple_name.is_static_initializer()
            })
    }
}
