// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Serializers.scala

use super::Deserializer;
use crate::Error;
use crate::flags::{ApplyFlags, ClosureFlags};
use crate::names::LocalName;
use crate::ops;
use crate::tags::*;
use crate::tree::{Closure, MatchCase, NewLambdaDescriptor, Tree, TreeKind, TreeOrJsSpread};
use crate::ty::Type;

impl Deserializer<'_> {
    /// Reads a tree: its tag, its position and its fields.
    pub fn tree(&mut self) -> Result<Tree, Error> {
        let tag = self.input.u8()?;
        self.tree_from_tag(tag)
    }

    /// Reads a count followed by that many trees.
    pub fn trees(&mut self) -> Result<Vec<Tree>, Error> {
        (0..self.input.count()?).map(|_| self.tree()).collect()
    }

    /// Reads a tree, or `None` for the empty-tree tag.
    pub fn opt_tree(&mut self) -> Result<Option<Tree>, Error> {
        match self.input.u8()? {
            EMPTY_TREE => Ok(None),
            tag => self.tree_from_tag(tag).map(Some),
        }
    }

    fn boxed(&mut self) -> Result<Box<Tree>, Error> {
        self.tree().map(Box::new)
    }

    fn spreads(&mut self) -> Result<Vec<TreeOrJsSpread>, Error> {
        (0..self.input.count()?)
            .map(|_| match self.input.u8()? {
                JS_SPREAD => {
                    let pos = self.pos()?;
                    Ok(TreeOrJsSpread::Spread { items: self.tree()?, pos })
                }
                tag => self.tree_from_tag(tag).map(TreeOrJsSpread::Tree),
            })
            .collect()
    }

    /// Reads the position and the fields of a tree after its tag (`readTreeFromTag`).
    fn tree_from_tag(&mut self, tag: u8) -> Result<Tree, Error> {
        use TreeKind::*;
        let pos = self.pos()?;
        let kind = match tag {
            VAR_DEF => VarDef {
                name: self.local_ident()?,
                original_name: self.original_name()?,
                vtpe: self.tpe()?,
                mutable: self.input.bool()?,
                rhs: self.boxed()?,
            },
            SKIP => Skip,
            BLOCK => Block(self.trees()?),
            LABELED => Labeled { label: self.label_name()?, tpe: self.tpe()?, body: self.boxed()? },
            ASSIGN => Assign { lhs: self.boxed()?, rhs: self.boxed()? },
            RETURN => Return { expr: self.boxed()?, label: self.label_name()? },
            IF => If { cond: self.boxed()?, thenp: self.boxed()?, elsep: self.boxed()?, tpe: self.tpe()? },
            LINK_TIME_IF => LinkTimeIf {
                cond: self.boxed()?,
                thenp: self.boxed()?,
                elsep: self.boxed()?,
                tpe: self.tpe()?,
            },
            WHILE => While { cond: self.boxed()?, body: self.boxed()? },
            FOR_IN => ForIn {
                obj: self.boxed()?,
                key_var: self.local_ident()?,
                key_var_original_name: self.original_name()?,
                body: self.boxed()?,
            },
            TRY_CATCH => TryCatch {
                block: self.boxed()?,
                err_var: self.local_ident()?,
                err_var_original_name: self.original_name()?,
                handler: self.boxed()?,
                tpe: self.tpe()?,
            },
            TRY_FINALLY => TryFinally { block: self.boxed()?, finalizer: self.boxed()? },
            MATCH => Match {
                selector: self.boxed()?,
                cases: (0..self.input.count()?)
                    .map(|_| Ok(MatchCase { alts: self.trees()?, body: self.tree()? }))
                    .collect::<Result<_, Error>>()?,
                default: self.boxed()?,
                tpe: self.tpe()?,
            },
            JS_AWAIT => JsAwait(self.boxed()?),
            DEBUGGER => Debugger,
            NEW => New { class_name: self.class_name()?, ctor: self.method_ident()?, args: self.trees()? },
            LOAD_MODULE => LoadModule(self.class_name()?),
            STORE_MODULE => StoreModule,
            SELECT => Select { qualifier: self.boxed()?, field: self.field_ident()?, tpe: self.tpe()? },
            SELECT_STATIC => SelectStatic { field: self.field_ident()?, tpe: self.tpe()? },
            SELECT_JS_NATIVE_MEMBER => {
                SelectJsNativeMember { class_name: self.class_name()?, member: self.method_ident()? }
            }
            APPLY => Apply {
                flags: ApplyFlags(self.input.i32()?),
                receiver: self.boxed()?,
                method: self.method_ident()?,
                args: self.trees()?,
                tpe: self.tpe()?,
            },
            APPLY_STATICALLY => ApplyStatically {
                flags: ApplyFlags(self.input.i32()?),
                receiver: self.boxed()?,
                class_name: self.class_name()?,
                method: self.method_ident()?,
                args: self.trees()?,
                tpe: self.tpe()?,
            },
            APPLY_STATIC => ApplyStatic {
                flags: ApplyFlags(self.input.i32()?),
                class_name: self.class_name()?,
                method: self.method_ident()?,
                args: self.trees()?,
                tpe: self.tpe()?,
            },
            APPLY_DYNAMIC_IMPORT => ApplyDynamicImport {
                flags: ApplyFlags(self.input.i32()?),
                class_name: self.class_name()?,
                method: self.method_ident()?,
                args: self.trees()?,
            },
            APPLY_TYPED_CLOSURE => ApplyTypedClosure {
                flags: ApplyFlags(self.input.i32()?),
                fun: self.boxed()?,
                args: self.trees()?,
            },
            NEW_LAMBDA => NewLambda {
                descriptor: Box::new(self.new_lambda_descriptor()?),
                fun: self.boxed()?,
                tpe: self.tpe()?,
            },
            UNARY_OP => {
                UnaryOp { op: ops::UnaryOp::from_code(i32::from(self.input.i8()?))?, lhs: self.boxed()? }
            }
            BINARY_OP => BinaryOp {
                op: ops::BinaryOp::from_code(i32::from(self.input.i8()?))?,
                lhs: self.boxed()?,
                rhs: self.boxed()?,
            },
            NEW_ARRAY => {
                let type_ref = self.array_type_ref()?;
                let [length] = <[Tree; 1]>::try_from(self.trees()?)
                    .map_err(|_| Error::invalid("NewArray with several lengths"))?;
                NewArray { type_ref, length: Box::new(length) }
            }
            ARRAY_VALUE => ArrayValue { type_ref: self.array_type_ref()?, elems: self.trees()? },
            ARRAY_SELECT => ArraySelect { array: self.boxed()?, index: self.boxed()?, tpe: self.tpe()? },
            RECORD_VALUE => {
                let Type::Record(fields) = self.tpe()? else {
                    return Err(Error::invalid("RecordValue without a record type"));
                };
                RecordValue { fields, elems: self.trees()? }
            }
            RECORD_SELECT => {
                RecordSelect { record: self.boxed()?, field: self.simple_field_ident()?, tpe: self.tpe()? }
            }
            IS_INSTANCE_OF => IsInstanceOf { expr: self.boxed()?, test_type: self.tpe()? },
            AS_INSTANCE_OF => AsInstanceOf { expr: self.boxed()?, tpe: self.tpe()? },
            _ => return self.js_or_literal(tag, pos),
        };
        Ok(Tree { kind, pos })
    }

    fn new_lambda_descriptor(&mut self) -> Result<NewLambdaDescriptor, Error> {
        Ok(NewLambdaDescriptor {
            super_class: self.class_name()?,
            interfaces: self.class_names()?,
            method_name: self.method_name()?,
            param_types: self.types()?,
            result_type: self.tpe()?,
        })
    }

    /// Reads the JS trees, literals, variable references and closures after their position.
    fn js_or_literal(&mut self, tag: u8, pos: crate::Position) -> Result<Tree, Error> {
        use TreeKind::*;
        let kind = match tag {
            JS_NEW => JsNew { ctor: self.boxed()?, args: self.spreads()? },
            JS_PRIVATE_SELECT => JsPrivateSelect { qualifier: self.boxed()?, field: self.field_ident()? },
            JS_SELECT => JsSelect { qualifier: self.boxed()?, item: self.boxed()? },
            JS_FUNCTION_APPLY => JsFunctionApply { fun: self.boxed()?, args: self.spreads()? },
            JS_METHOD_APPLY => {
                JsMethodApply { receiver: self.boxed()?, method: self.boxed()?, args: self.spreads()? }
            }
            JS_SUPER_SELECT => {
                JsSuperSelect { super_class: self.boxed()?, receiver: self.boxed()?, item: self.boxed()? }
            }
            JS_SUPER_METHOD_CALL => JsSuperMethodCall {
                super_class: self.boxed()?,
                receiver: self.boxed()?,
                method: self.boxed()?,
                args: self.spreads()?,
            },
            JS_SUPER_CONSTRUCTOR_CALL => JsSuperConstructorCall(self.spreads()?),
            JS_IMPORT_CALL => JsImportCall(self.boxed()?),
            JS_NEW_TARGET => JsNewTarget,
            JS_IMPORT_META => JsImportMeta,
            LOAD_JS_CONSTRUCTOR => LoadJsConstructor(self.class_name()?),
            LOAD_JS_MODULE => LoadJsModule(self.class_name()?),
            JS_DELETE => JsDelete { qualifier: self.boxed()?, item: self.boxed()? },
            JS_UNARY_OP => {
                JsUnaryOp { op: ops::JsUnaryOp::from_code(self.input.i32()?)?, lhs: self.boxed()? }
            }
            JS_BINARY_OP => JsBinaryOp {
                op: ops::JsBinaryOp::from_code(self.input.i32()?)?,
                lhs: self.boxed()?,
                rhs: self.boxed()?,
            },
            JS_ARRAY_CONSTR => JsArrayConstr(self.spreads()?),
            JS_OBJECT_CONSTR => JsObjectConstr(
                (0..self.input.count()?)
                    .map(|_| Ok((self.tree()?, self.tree()?)))
                    .collect::<Result<_, Error>>()?,
            ),
            JS_GLOBAL_REF => JsGlobalRef(self.string()?),
            JS_TYPE_OF_GLOBAL_REF => {
                let global_ref = self.tree()?;
                if !matches!(global_ref.kind, JsGlobalRef(_)) {
                    return Err(Error::invalid("JSTypeOfGlobalRef without a JSGlobalRef"));
                }
                JsTypeOfGlobalRef(Box::new(global_ref))
            }
            UNDEFINED => Undefined,
            NULL => Null,
            BOOLEAN_LITERAL => BooleanLiteral(self.input.bool()?),
            CHAR_LITERAL => CharLiteral(self.input.u16()?),
            BYTE_LITERAL => ByteLiteral(self.input.i8()?),
            SHORT_LITERAL => ShortLiteral(self.input.i16()?),
            INT_LITERAL => IntLiteral(self.input.i32()?),
            LONG_LITERAL => LongLiteral(self.input.i64()?),
            FLOAT_LITERAL => FloatLiteral(self.input.f32()?),
            DOUBLE_LITERAL => DoubleLiteral(self.input.f64()?),
            STRING_LITERAL => StringLiteral(self.string()?),
            CLASS_OF => ClassOf(self.type_ref()?),
            LINK_TIME_PROPERTY => LinkTimeProperty { name: self.string()?, tpe: self.tpe()? },
            VAR_REF => VarRef { name: self.local_name()?, tpe: self.tpe()? },
            THIS => VarRef { name: LocalName::this(), tpe: self.tpe()? },
            CLOSURE => Closure(Box::new(self.closure()?)),
            CREATE_JS_CLASS => {
                CreateJsClass { class_name: self.class_name()?, capture_values: self.trees()? }
            }
            _ => return Err(Error::invalid(format!("tree tag {tag}"))),
        };
        Ok(Tree { kind, pos })
    }

    fn closure(&mut self) -> Result<Closure, Error> {
        let flags = ClosureFlags(self.input.u8()?);
        let capture_params = self.param_defs()?;
        let params = self.param_defs()?;
        let (rest_param, result_type) =
            if flags.typed() { (None, self.tpe()?) } else { (self.opt_param_def()?, Type::Any) };
        let body = self.tree()?;
        let capture_values = self.trees()?;
        Ok(Closure { flags, capture_params, params, rest_param, result_type, body, capture_values })
    }
}
