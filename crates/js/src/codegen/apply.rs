// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Calls: super calls, instantiations and calls of methods (dotty's `genApply`, `genSuperCall`,
//! `genApplyNew`, `genNormalApply`, `genApplyMethod*`).

use super::encode::{BOXED_UNIT_CLASS, type_ref};
use super::refs::Qualifier;
use super::{Gen, unsupported};
use lower::Result;
use sjsir::{ApplyFlags, Position, Tree, TreeKind, Type, TypeRef};
use tasty::SymbolId;
use tasty::tags::{PRIVATE, STATIC};
use typer::tpd::{TNodeId, Tree as T};

/// The erasure letters of the primitives whose boxes are JS primitives.
const BOXED_PRIMITIVES: &str = "zcbsijfd";

impl Gen<'_, '_> {
    /// Tells whether instances of class `c` are JS primitives, which `new` does not create
    /// (dotty's `isHijackedClass`): `String`, the primitives' boxes and the units'.
    fn is_hijacked(&self, c: SymbolId) -> bool {
        let name = self.l.u.binary_name(c);
        let boxed = BOXED_PRIMITIVES.chars().any(|p| lower::boxed_class(p) == Some(name.as_str()));
        c == self.l.u.defn().string || boxed || name == tasty::defn::BOXED_UNIT || name == BOXED_UNIT_CLASS
    }

    /// Tells whether member `m` is static (dotty's `JavaStatic`): flagged so, or a member of the
    /// object of a Java class.
    pub fn is_java_static(&self, m: SymbolId) -> bool {
        let owner = self.l.u.symbol(m).owner;
        self.l.u.symbol(m).flags.has(STATIC) || owner.is_some_and(|o| lower::is_jdk_object(self.l.u, o))
    }

    /// Strips the type arguments from function `fun` of a call (dotty's `qualifierOf` and the
    /// symbol of a `TypeApply`).
    pub fn called_fun(&self, fun: TNodeId) -> TNodeId {
        match *self.l.tpd.tree(fun) {
            T::TypeApply { fun, .. } => self.called_fun(fun),
            _ => fun,
        }
    }

    /// Generates call `t` (dotty's `genApply`): a super call, an instantiation, a primitive
    /// operation, a boxing, or a call of a method.
    pub fn gen_apply(&mut self, t: TNodeId, stat: bool) -> Result<Tree> {
        let T::Apply { fun, args } = *self.l.tpd.tree(t) else { unreachable!("a call") };
        let fun = self.called_fun(fun);
        let args = self.l.tpd.items(args).to_vec();
        if let T::Select { qualifier, .. } = *self.l.tpd.tree(fun) {
            match *self.l.tpd.tree(qualifier) {
                T::Super { qual, .. } => return self.gen_super_call(t, fun, qual, &args),
                T::New { .. } => return self.gen_new(t, fun, qualifier, &args),
                _ => {}
            }
        }
        if let Some(tree) = self.gen_primitive(t, stat)? {
            return Ok(tree);
        }
        self.gen_normal_apply(t, fun, &args)
    }

    /// Generates super call `t` of `fun` on `this` tree `qual` (dotty's `genSuperCall`), which
    /// stores the object after its super constructor call.
    fn gen_super_call(&mut self, t: TNodeId, fun: TNodeId, qual: TNodeId, args: &[TNodeId]) -> Result<Tree> {
        let pos = self.pos_of(t);
        let m = self.l.tpd.sym(fun).expect("a called method");
        let receiver = self.gen_expr(qual)?;
        let args = self.gen_args(m, args)?;
        let call = self.apply_method_statically(receiver, m, args, &pos)?;
        let class = self.class.expect("a class");
        let in_constructor = self.method.is_some_and(|c| self.is_class_constructor(c));
        if self.l.u.is_static_module(class) && !self.module_initialized && in_constructor {
            self.module_initialized = true;
            let store = Tree::new(TreeKind::StoreModule, pos.clone());
            return Ok(Tree::block(vec![call, store], pos));
        }
        Ok(call)
    }

    /// Generates instantiation `t` of `fun` on `new` tree `new` (dotty's `genApplyNew`, and
    /// `newArray` of one dimension for an array).
    fn gen_new(&mut self, t: TNodeId, fun: TNodeId, new: TNodeId, args: &[TNodeId]) -> Result<Tree> {
        let pos = self.pos_of(t);
        let ctor = self.l.tpd.sym(fun).expect("a constructor");
        let tpe = self.l.tpd.tpe(new);
        if self.l.u.is_class_named(tpe, tasty::defn::ARRAY)
            && let TypeRef::Array(type_ref) = type_ref(&self.l.u.erase(tpe))?
        {
            let &[length] = args else {
                return unsupported(self.l.tpd.span(t), "arrays of several dimensions");
            };
            let length = Box::new(self.gen_expr(length)?);
            let array = Tree::new(TreeKind::NewArray { type_ref: type_ref.clone(), length }, pos.clone());
            let tpe = Type::Array { type_ref, nullable: true, exact: false };
            return Ok(Tree::new(TreeKind::AsInstanceOf { expr: Box::new(array), tpe }, pos));
        }
        let class = self.l.u.class_symbol(self.l.tpd.tpe(new)).expect("an instantiated class");
        if self.is_hijacked(class) {
            return self.gen_new_hijacked(class, ctor, args, pos);
        }
        let class_name = self.class_name(class)?;
        let ctor = self.method_ident(ctor, &pos)?;
        let m = self.l.tpd.sym(fun).expect("a constructor");
        let args = self.gen_args(m, args)?;
        Ok(Tree::new(TreeKind::New { class_name, ctor, args }, pos))
    }

    /// Generates call `t` of method `fun` (dotty's `genNormalApply`): a static method, or an
    /// instance method on its receiver.
    fn gen_normal_apply(&mut self, t: TNodeId, fun: TNodeId, args: &[TNodeId]) -> Result<Tree> {
        let pos = self.pos_of(t);
        let Some(m) = self.l.tpd.sym(fun) else {
            return unsupported(self.l.tpd.span(t), "a call of a function value on Scala.js");
        };
        if self.is_delambdafy_target(m) {
            return self.gen_apply_inline(t, fun, args);
        }
        if self.is_java_static(m) {
            let args = self.gen_args(m, args)?;
            return self.apply_static(m, args, &pos);
        }
        let receiver = match *self.l.tpd.tree(fun) {
            T::Select { qualifier, .. } => Qualifier::Tree(qualifier),
            _ => match self.ident_prefix(fun) {
                Some(q) => q,
                None => {
                    return unsupported(
                        self.l.tpd.span(t),
                        "a call of a member of a path or a local method on Scala.js",
                    );
                }
            },
        };
        let receiver = self.gen_qualifier(receiver)?;
        let args = self.gen_args(m, args)?;
        match self.l.u.symbol(m).flags.has(PRIVATE) || self.is_class_constructor(m) {
            true => self.apply_method_statically(receiver, m, args, &pos),
            false => self.apply_method(receiver, m, args, &pos),
        }
    }

    /// Calls method `m` of `receiver` dynamically (dotty's `genApplyMethod`).
    pub fn apply_method(
        &mut self,
        receiver: Tree,
        m: SymbolId,
        args: Vec<Tree>,
        pos: &Position,
    ) -> Result<Tree> {
        let method = self.method_ident(m, pos)?;
        let tpe = self.result_type(m)?;
        let kind =
            TreeKind::Apply { flags: ApplyFlags::default(), receiver: Box::new(receiver), method, args, tpe };
        Ok(Tree::new(kind, pos.clone()))
    }

    /// Calls method `m` of `receiver` statically (dotty's `genApplyMethodStatically`).
    pub fn apply_method_statically(
        &mut self,
        receiver: Tree,
        m: SymbolId,
        args: Vec<Tree>,
        pos: &Position,
    ) -> Result<Tree> {
        let mut flags = ApplyFlags::default();
        if self.is_class_constructor(m) {
            flags = flags.with_constructor();
        } else if self.l.u.symbol(m).flags.has(PRIVATE) {
            flags = flags.with_private();
        }
        let owner = self.l.u.symbol(m).owner.expect("a method's class");
        let class_name = self.class_name(owner)?;
        let method = self.method_ident(m, pos)?;
        let tpe = self.result_type(m)?;
        let receiver = Box::new(receiver);
        Ok(Tree::new(
            TreeKind::ApplyStatically { flags, receiver, class_name, method, args, tpe },
            pos.clone(),
        ))
    }

    /// Calls static method `m` (dotty's `genApplyStatic`).
    pub fn apply_static(&mut self, m: SymbolId, args: Vec<Tree>, pos: &Position) -> Result<Tree> {
        let mut flags = ApplyFlags::default();
        if self.l.u.symbol(m).flags.has(PRIVATE) {
            flags = flags.with_private();
        }
        let owner = self.l.u.symbol(m).owner.expect("a method's class");
        let class_name = self.class_name(owner)?;
        let method = self.method_ident(m, pos)?;
        let tpe = self.result_type(m)?;
        Ok(Tree::new(TreeKind::ApplyStatic { flags, class_name, method, args, tpe }, pos.clone()))
    }

    /// Converts the result type of method `m` to an IR type, `void` for a constructor.
    fn result_type(&mut self, m: SymbolId) -> Result<Type> {
        match self.l.u.is_constructor(m) {
            true => Ok(Type::Void),
            false => {
                let result = self.l.u.erased_method(m).1;
                self.ir_type(&result)
            }
        }
    }
}
