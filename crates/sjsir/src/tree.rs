// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Trees.scala

use crate::flags::{ApplyFlags, ClosureFlags};
use crate::names::{ClassName, FieldName, LabelName, LocalName, MethodName, SimpleFieldName};
use crate::ops::{BinaryOp, JsBinaryOp, JsUnaryOp, UnaryOp};
use crate::position::Position;
use crate::ty::{ArrayTypeRef, OriginalName, RecordField, Type, TypeRef};
use crate::utf16::Utf16String;

/// A statement or expression with its position.
#[derive(Clone, PartialEq, Debug)]
pub struct Tree {
    pub kind: TreeKind,
    pub pos: Position,
}

/// A local name with the position of its occurrence.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LocalIdent {
    pub name: LocalName,
    pub pos: Position,
}

/// A record field name with the position of its occurrence.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SimpleFieldIdent {
    pub name: SimpleFieldName,
    pub pos: Position,
}

/// A field name with the position of its occurrence.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FieldIdent {
    pub name: FieldName,
    pub pos: Position,
}

/// A method name with the position of its occurrence.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MethodIdent {
    pub name: MethodName,
    pub pos: Position,
}

/// A class name with the position of its occurrence.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClassIdent {
    pub name: ClassName,
    pub pos: Position,
}

/// A parameter of a method, closure or JS class.
#[derive(Clone, PartialEq, Debug)]
pub struct ParamDef {
    pub name: LocalIdent,
    pub original_name: OriginalName,
    pub ptpe: Type,
    pub mutable: bool,
    pub pos: Position,
}

/// An argument of a JS call: a tree, or `...items` spreading an array.
#[derive(Clone, PartialEq, Debug)]
pub enum TreeOrJsSpread {
    Tree(Tree),
    Spread { items: Tree, pos: Position },
}

/// A case of a `Match`: its alternatives (int, string or null literals) and its body.
#[derive(Clone, PartialEq, Debug)]
pub struct MatchCase {
    pub alts: Vec<Tree>,
    pub body: Tree,
}

/// The shape of the anonymous class a `NewLambda` instantiates.
#[derive(Clone, PartialEq, Debug)]
pub struct NewLambdaDescriptor {
    pub super_class: ClassName,
    pub interfaces: Vec<ClassName>,
    pub method_name: MethodName,
    pub param_types: Vec<Type>,
    pub result_type: Type,
}

/// A closure with explicit captures; typed if `flags.typed()`.
#[derive(Clone, PartialEq, Debug)]
pub struct Closure {
    pub flags: ClosureFlags,
    pub capture_params: Vec<ParamDef>,
    pub params: Vec<ParamDef>,
    pub rest_param: Option<ParamDef>,
    /// The result type of a typed closure; `any` for a JS closure.
    pub result_type: Type,
    pub body: Tree,
    pub capture_values: Vec<Tree>,
}

/// The node of a [`Tree`]. Fields named `tpe` hold the node's type where the IR stores it.
#[derive(Clone, PartialEq, Debug)]
pub enum TreeKind {
    VarDef {
        name: LocalIdent,
        original_name: OriginalName,
        vtpe: Type,
        mutable: bool,
        rhs: Box<Tree>,
    },
    Skip,
    /// A block of two or more statements, none of them a block or a skip.
    Block(Vec<Tree>),
    Labeled {
        label: LabelName,
        tpe: Type,
        body: Box<Tree>,
    },
    Assign {
        lhs: Box<Tree>,
        rhs: Box<Tree>,
    },
    Return {
        expr: Box<Tree>,
        label: LabelName,
    },
    If {
        cond: Box<Tree>,
        thenp: Box<Tree>,
        elsep: Box<Tree>,
        tpe: Type,
    },
    LinkTimeIf {
        cond: Box<Tree>,
        thenp: Box<Tree>,
        elsep: Box<Tree>,
        tpe: Type,
    },
    While {
        cond: Box<Tree>,
        body: Box<Tree>,
    },
    ForIn {
        obj: Box<Tree>,
        key_var: LocalIdent,
        key_var_original_name: OriginalName,
        body: Box<Tree>,
    },
    TryCatch {
        block: Box<Tree>,
        err_var: LocalIdent,
        err_var_original_name: OriginalName,
        handler: Box<Tree>,
        tpe: Type,
    },
    TryFinally {
        block: Box<Tree>,
        finalizer: Box<Tree>,
    },
    Match {
        selector: Box<Tree>,
        cases: Vec<MatchCase>,
        default: Box<Tree>,
        tpe: Type,
    },
    JsAwait(Box<Tree>),
    Debugger,

    New {
        class_name: ClassName,
        ctor: MethodIdent,
        args: Vec<Tree>,
    },
    LoadModule(ClassName),
    StoreModule,
    Select {
        qualifier: Box<Tree>,
        field: FieldIdent,
        tpe: Type,
    },
    SelectStatic {
        field: FieldIdent,
        tpe: Type,
    },
    SelectJsNativeMember {
        class_name: ClassName,
        member: MethodIdent,
    },
    Apply {
        flags: ApplyFlags,
        receiver: Box<Tree>,
        method: MethodIdent,
        args: Vec<Tree>,
        tpe: Type,
    },
    ApplyStatically {
        flags: ApplyFlags,
        receiver: Box<Tree>,
        class_name: ClassName,
        method: MethodIdent,
        args: Vec<Tree>,
        tpe: Type,
    },
    ApplyStatic {
        flags: ApplyFlags,
        class_name: ClassName,
        method: MethodIdent,
        args: Vec<Tree>,
        tpe: Type,
    },
    ApplyDynamicImport {
        flags: ApplyFlags,
        class_name: ClassName,
        method: MethodIdent,
        args: Vec<Tree>,
    },
    ApplyTypedClosure {
        flags: ApplyFlags,
        fun: Box<Tree>,
        args: Vec<Tree>,
    },
    NewLambda {
        descriptor: Box<NewLambdaDescriptor>,
        fun: Box<Tree>,
        tpe: Type,
    },
    UnaryOp {
        op: UnaryOp,
        lhs: Box<Tree>,
    },
    BinaryOp {
        op: BinaryOp,
        lhs: Box<Tree>,
        rhs: Box<Tree>,
    },
    NewArray {
        type_ref: ArrayTypeRef,
        length: Box<Tree>,
    },
    ArrayValue {
        type_ref: ArrayTypeRef,
        elems: Vec<Tree>,
    },
    ArraySelect {
        array: Box<Tree>,
        index: Box<Tree>,
        tpe: Type,
    },
    RecordValue {
        fields: Vec<RecordField>,
        elems: Vec<Tree>,
    },
    RecordSelect {
        record: Box<Tree>,
        field: SimpleFieldIdent,
        tpe: Type,
    },
    IsInstanceOf {
        expr: Box<Tree>,
        test_type: Type,
    },
    AsInstanceOf {
        expr: Box<Tree>,
        tpe: Type,
    },

    JsNew {
        ctor: Box<Tree>,
        args: Vec<TreeOrJsSpread>,
    },
    JsPrivateSelect {
        qualifier: Box<Tree>,
        field: FieldIdent,
    },
    JsSelect {
        qualifier: Box<Tree>,
        item: Box<Tree>,
    },
    JsFunctionApply {
        fun: Box<Tree>,
        args: Vec<TreeOrJsSpread>,
    },
    JsMethodApply {
        receiver: Box<Tree>,
        method: Box<Tree>,
        args: Vec<TreeOrJsSpread>,
    },
    JsSuperSelect {
        super_class: Box<Tree>,
        receiver: Box<Tree>,
        item: Box<Tree>,
    },
    JsSuperMethodCall {
        super_class: Box<Tree>,
        receiver: Box<Tree>,
        method: Box<Tree>,
        args: Vec<TreeOrJsSpread>,
    },
    JsSuperConstructorCall(Vec<TreeOrJsSpread>),
    JsImportCall(Box<Tree>),
    JsNewTarget,
    JsImportMeta,
    LoadJsConstructor(ClassName),
    LoadJsModule(ClassName),
    JsDelete {
        qualifier: Box<Tree>,
        item: Box<Tree>,
    },
    JsUnaryOp {
        op: JsUnaryOp,
        lhs: Box<Tree>,
    },
    JsBinaryOp {
        op: JsBinaryOp,
        lhs: Box<Tree>,
        rhs: Box<Tree>,
    },
    JsArrayConstr(Vec<TreeOrJsSpread>),
    JsObjectConstr(Vec<(Tree, Tree)>),
    JsGlobalRef(Utf16String),
    /// `typeof` of a global reference; the tree is a [`TreeKind::JsGlobalRef`].
    JsTypeOfGlobalRef(Box<Tree>),

    Undefined,
    Null,
    BooleanLiteral(bool),
    CharLiteral(u16),
    ByteLiteral(i8),
    ShortLiteral(i16),
    IntLiteral(i32),
    LongLiteral(i64),
    FloatLiteral(f32),
    DoubleLiteral(f64),
    StringLiteral(Utf16String),
    ClassOf(TypeRef),
    LinkTimeProperty {
        name: Utf16String,
        tpe: Type,
    },

    /// A local variable, or `this` when the name is [`LocalName::this`].
    VarRef {
        name: LocalName,
        tpe: Type,
    },
    Closure(Box<Closure>),
    CreateJsClass {
        class_name: ClassName,
        capture_values: Vec<Tree>,
    },
}

impl Tree {
    /// Creates a tree of `kind` at `pos`.
    pub fn new(kind: TreeKind, pos: Position) -> Self {
        Tree { kind, pos }
    }
}
