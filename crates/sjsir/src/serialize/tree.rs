// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Serializers.scala

use super::Serializer;
use crate::Error;
use crate::tags::{EMPTY_TREE, JS_SPREAD, VAR_REF, tree_tag};
use crate::tree::{Closure, Tree, TreeKind, TreeOrJsSpread};
use crate::ty::Type;

impl Serializer {
    /// Writes a tree: its tag, its position and its fields (`Serializer.writeTree`).
    pub fn tree(&mut self, tree: &Tree) -> Result<(), Error> {
        use TreeKind::*;
        let tag = tree_tag(&tree.kind);
        self.out.u8(tag);
        self.pos(&tree.pos);
        match &tree.kind {
            VarDef { name, original_name, vtpe, mutable, rhs } => {
                self.local_ident(name);
                self.original_name(original_name);
                self.tpe(vtpe);
                self.out.bool(*mutable);
                self.tree(rhs)?;
            }
            Skip | Debugger | StoreModule | JsNewTarget | JsImportMeta | Undefined | Null => {}
            Block(stats) => self.trees(stats)?,
            Labeled { label, tpe, body } => {
                self.name(label.as_str());
                self.tpe(tpe);
                self.tree(body)?;
            }
            Assign { lhs, rhs } => self.tree_list([lhs, rhs])?,
            Return { expr, label } => {
                self.tree(expr)?;
                self.name(label.as_str());
            }
            If { cond, thenp, elsep, tpe } | LinkTimeIf { cond, thenp, elsep, tpe } => {
                self.tree_list([cond, thenp, elsep])?;
                self.tpe(tpe);
            }
            While { cond, body } => self.tree_list([cond, body])?,
            ForIn { obj, key_var, key_var_original_name, body } => {
                self.tree(obj)?;
                self.local_ident(key_var);
                self.original_name(key_var_original_name);
                self.tree(body)?;
            }
            TryCatch { block, err_var, err_var_original_name, handler, tpe } => {
                self.tree(block)?;
                self.local_ident(err_var);
                self.original_name(err_var_original_name);
                self.tree(handler)?;
                self.tpe(tpe);
            }
            TryFinally { block, finalizer } => self.tree_list([block, finalizer])?,
            Match { selector, cases, default, tpe } => {
                self.tree(selector)?;
                self.out.count(cases.len());
                for case in cases {
                    self.trees(&case.alts)?;
                    self.tree(&case.body)?;
                }
                self.tree(default)?;
                self.tpe(tpe);
            }
            JsAwait(arg) | JsImportCall(arg) | JsTypeOfGlobalRef(arg) => self.tree(arg)?,
            New { class_name, ctor, args } => {
                self.name(class_name.as_str());
                self.method_ident(ctor);
                self.trees(args)?;
            }
            LoadModule(c) | LoadJsConstructor(c) | LoadJsModule(c) => self.name(c.as_str()),
            Select { qualifier, field, tpe } => {
                self.tree(qualifier)?;
                self.field_ident(field);
                self.tpe(tpe);
            }
            SelectStatic { field, tpe } => {
                self.field_ident(field);
                self.tpe(tpe);
            }
            SelectJsNativeMember { class_name, member } => {
                self.name(class_name.as_str());
                self.method_ident(member);
            }
            Apply { flags, receiver, method, args, tpe } => {
                self.out.i32(flags.0);
                self.tree(receiver)?;
                self.method_ident(method);
                self.trees(args)?;
                self.tpe(tpe);
            }
            ApplyStatically { flags, receiver, class_name, method, args, tpe } => {
                self.out.i32(flags.0);
                self.tree(receiver)?;
                self.name(class_name.as_str());
                self.method_ident(method);
                self.trees(args)?;
                self.tpe(tpe);
            }
            ApplyStatic { flags, class_name, method, args, tpe } => {
                self.out.i32(flags.0);
                self.name(class_name.as_str());
                self.method_ident(method);
                self.trees(args)?;
                self.tpe(tpe);
            }
            ApplyDynamicImport { flags, class_name, method, args } => {
                self.out.i32(flags.0);
                self.name(class_name.as_str());
                self.method_ident(method);
                self.trees(args)?;
            }
            ApplyTypedClosure { flags, fun, args } => {
                self.out.i32(flags.0);
                self.tree(fun)?;
                self.trees(args)?;
            }
            NewLambda { descriptor: d, fun, tpe } => {
                self.name(d.super_class.as_str());
                self.out.count(d.interfaces.len());
                d.interfaces.iter().for_each(|i| self.name(i.as_str()));
                self.method_name(&d.method_name);
                self.types(&d.param_types);
                self.tpe(&d.result_type);
                self.tree(fun)?;
                self.tpe(tpe);
            }
            UnaryOp { op, lhs } => {
                self.out.u8(op.code() as u8);
                self.tree(lhs)?;
            }
            BinaryOp { op, lhs, rhs } => {
                self.out.u8(op.code() as u8);
                self.tree_list([lhs, rhs])?;
            }
            NewArray { type_ref, length } => {
                self.array_type_ref(type_ref);
                self.out.count(1);
                self.tree(length)?;
            }
            ArrayValue { type_ref, elems } => {
                self.array_type_ref(type_ref);
                self.trees(elems)?;
            }
            ArraySelect { array, index, tpe } => {
                self.tree_list([array, index])?;
                self.tpe(tpe);
            }
            RecordValue { fields, elems } => {
                self.tpe(&Type::Record(fields.clone()));
                self.trees(elems)?;
            }
            RecordSelect { record, field, tpe } => {
                self.tree(record)?;
                self.pos(&field.pos);
                self.name(field.name.as_str());
                self.tpe(tpe);
            }
            IsInstanceOf { expr, test_type: tpe } | AsInstanceOf { expr, tpe } => {
                self.tree(expr)?;
                self.tpe(tpe);
            }
            JsNew { ctor: fun, args } | JsFunctionApply { fun, args } => {
                self.tree(fun)?;
                self.spreads(args)?;
            }
            JsPrivateSelect { qualifier, field } => {
                self.tree(qualifier)?;
                self.field_ident(field);
            }
            JsSelect { qualifier, item } | JsDelete { qualifier, item } => {
                self.tree_list([qualifier, item])?
            }
            JsMethodApply { receiver, method, args } => {
                self.tree_list([receiver, method])?;
                self.spreads(args)?;
            }
            JsSuperSelect { super_class, receiver, item } => self.tree_list([super_class, receiver, item])?,
            JsSuperMethodCall { super_class, receiver, method, args } => {
                self.tree_list([super_class, receiver, method])?;
                self.spreads(args)?;
            }
            JsSuperConstructorCall(args) | JsArrayConstr(args) => self.spreads(args)?,
            JsUnaryOp { op, lhs } => {
                self.out.i32(op.code());
                self.tree(lhs)?;
            }
            JsBinaryOp { op, lhs, rhs } => {
                self.out.i32(op.code());
                self.tree_list([lhs, rhs])?;
            }
            JsObjectConstr(fields) => {
                self.out.count(fields.len());
                for (key, value) in fields {
                    self.tree(key)?;
                    self.tree(value)?;
                }
            }
            JsGlobalRef(name) | StringLiteral(name) => self.string(name),
            BooleanLiteral(v) => self.out.bool(*v),
            CharLiteral(v) => self.out.u16(*v),
            ByteLiteral(v) => self.out.i8(*v),
            ShortLiteral(v) => self.out.i16(*v),
            IntLiteral(v) => self.out.i32(*v),
            LongLiteral(v) => self.out.i64(*v),
            FloatLiteral(v) => self.out.f32(*v),
            DoubleLiteral(v) => self.out.f64(*v),
            ClassOf(type_ref) => self.type_ref(type_ref),
            LinkTimeProperty { name, tpe } => {
                self.string(name);
                self.tpe(tpe);
            }
            VarRef { name, tpe } => {
                if tag == VAR_REF {
                    self.name(name.as_str());
                }
                self.tpe(tpe);
            }
            Closure(c) => self.closure(c)?,
            CreateJsClass { class_name, capture_values } => {
                self.name(class_name.as_str());
                self.trees(capture_values)?;
            }
        }
        Ok(())
    }

    fn closure(&mut self, c: &Closure) -> Result<(), Error> {
        self.out.u8(c.flags.0);
        self.param_defs(&c.capture_params);
        self.param_defs(&c.params);
        if c.flags.typed() {
            if c.rest_param.is_some() {
                return Err(Error::invalid("cannot serialize a typed closure with a rest param"));
            }
            self.tpe(&c.result_type);
        } else {
            if c.result_type != Type::Any {
                return Err(Error::invalid("cannot serialize a JS closure whose result is not any"));
            }
            self.opt_param_def(&c.rest_param);
        }
        self.tree(&c.body)?;
        self.trees(&c.capture_values)
    }

    fn tree_list<const N: usize>(&mut self, trees: [&Tree; N]) -> Result<(), Error> {
        trees.into_iter().try_for_each(|t| self.tree(t))
    }

    /// Writes a count followed by the trees.
    pub fn trees(&mut self, trees: &[Tree]) -> Result<(), Error> {
        self.out.count(trees.len());
        trees.iter().try_for_each(|t| self.tree(t))
    }

    /// Writes the tree, or the empty-tree tag for `None`.
    pub fn opt_tree(&mut self, tree: &Option<Tree>) -> Result<(), Error> {
        let Some(t) = tree else {
            self.out.u8(EMPTY_TREE);
            return Ok(());
        };
        self.tree(t)
    }

    fn spreads(&mut self, args: &[TreeOrJsSpread]) -> Result<(), Error> {
        self.out.count(args.len());
        for arg in args {
            match arg {
                TreeOrJsSpread::Tree(t) => self.tree(t)?,
                TreeOrJsSpread::Spread { items, pos } => {
                    self.out.u8(JS_SPREAD);
                    self.pos(pos);
                    self.tree(items)?;
                }
            }
        }
        Ok(())
    }
}
