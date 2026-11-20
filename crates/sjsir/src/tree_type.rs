// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Trees.scala

use crate::names::{CLASS_CLASS, ClassName};
use crate::tree::{Tree, TreeKind};
use crate::ty::Type;

fn class_type(name: &ClassName, nullable: bool) -> Type {
    Type::Class { name: name.clone(), nullable, exact: true }
}

impl Tree {
    /// Determines the type of the tree: the stored `tpe`, or the one its node implies
    /// (`Tree.tpe` in Scala.js), such as the last statement's type for a block.
    pub fn tpe(&self) -> Type {
        use TreeKind::*;
        match &self.kind {
            VarDef { .. }
            | Skip
            | Assign { .. }
            | ForIn { .. }
            | Debugger
            | StoreModule
            | JsSuperConstructorCall(_)
            | JsDelete { .. } => Type::Void,
            Block(stats) => stats.last().map_or(Type::Void, Tree::tpe),
            Return { .. } => Type::Nothing,
            While { cond, .. } => match cond.kind {
                BooleanLiteral(true) => Type::Nothing,
                _ => Type::Void,
            },
            TryFinally { block, .. } => block.tpe(),

            Labeled { tpe, .. }
            | If { tpe, .. }
            | LinkTimeIf { tpe, .. }
            | TryCatch { tpe, .. }
            | Match { tpe, .. }
            | Select { tpe, .. }
            | SelectStatic { tpe, .. }
            | Apply { tpe, .. }
            | ApplyStatically { tpe, .. }
            | ApplyStatic { tpe, .. }
            | NewLambda { tpe, .. }
            | ArraySelect { tpe, .. }
            | RecordSelect { tpe, .. }
            | AsInstanceOf { tpe, .. }
            | LinkTimeProperty { tpe, .. }
            | VarRef { tpe, .. } => tpe.clone(),

            New { class_name, .. } => class_type(class_name, false),
            LoadModule(class_name) => class_type(class_name, true),
            ApplyTypedClosure { fun, .. } => match fun.tpe() {
                Type::Closure { result_type, .. } => *result_type,
                _ => Type::Nothing,
            },
            UnaryOp { op, lhs } => op.result_type(&lhs.tpe()),
            BinaryOp { op, .. } => op.result_type(),
            NewArray { type_ref, .. } | ArrayValue { type_ref, .. } => {
                Type::Array { type_ref: type_ref.clone(), nullable: false, exact: true }
            }
            RecordValue { fields, .. } => Type::Record(fields.clone()),
            IsInstanceOf { .. } => Type::Boolean,
            JsBinaryOp { op, .. } => op.result_type(),
            JsArrayConstr(_) | JsObjectConstr(_) => Type::AnyNotNull,

            JsAwait(_)
            | SelectJsNativeMember { .. }
            | ApplyDynamicImport { .. }
            | JsNew { .. }
            | JsPrivateSelect { .. }
            | JsSelect { .. }
            | JsFunctionApply { .. }
            | JsMethodApply { .. }
            | JsSuperSelect { .. }
            | JsSuperMethodCall { .. }
            | JsImportCall(_)
            | JsNewTarget
            | JsImportMeta
            | LoadJsConstructor(_)
            | LoadJsModule(_)
            | JsUnaryOp { .. }
            | JsGlobalRef(_)
            | JsTypeOfGlobalRef(_)
            | CreateJsClass { .. } => Type::Any,

            Undefined => Type::Undef,
            Null => Type::Null,
            BooleanLiteral(_) => Type::Boolean,
            CharLiteral(_) => Type::Char,
            ByteLiteral(_) => Type::Byte,
            ShortLiteral(_) => Type::Short,
            IntLiteral(_) => Type::Int,
            LongLiteral(_) => Type::Long,
            FloatLiteral(_) => Type::Float,
            DoubleLiteral(_) => Type::Double,
            StringLiteral(_) => Type::String,
            ClassOf(_) => {
                let name = ClassName::new(CLASS_CLASS).expect("well-known class name");
                class_type(&name, false)
            }
            Closure(c) if c.flags.typed() => Type::Closure {
                param_types: c.params.iter().map(|p| p.ptpe.clone()).collect(),
                result_type: Box::new(c.result_type.clone()),
                nullable: false,
            },
            Closure(_) => Type::AnyNotNull,
        }
    }
}
