// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Calls of members of JS types (dotty's JS cases of `genNormalApply`,
//! `genApplyJSMethodGeneric`).

use super::js_globals::JsReceiver;
use super::js_types::Convention;
use super::refs::Qualifier;
use super::{Gen, unsupported};
use lower::{Known, Result};
use sjsir::{Position, Tree, TreeKind, TreeOrJsSpread, Utf16String};
use syntax::ast::Span;
use tasty::{Erased, SymbolId};
use typer::tpd::{TNodeId, Tree as T};

/// The method of JS functions calling them with an explicit `this`.
const THIS_FUNCTION_CALL: &str = "call";

/// A call of a JS member: where it is, the member, its receiver and its arguments.
pub struct JsCall {
    pub at: Span,
    pub pos: Position,
    pub member: SymbolId,
    pub receiver: JsReceiver,
    pub args: Vec<TreeOrJsSpread>,
}

impl Gen<'_, '_> {
    /// Generates call `t` of member `m` of a JS type through `fun` with `args` (dotty's JS case
    /// of `genNormalApply`): a private member of a non-native JS class statically with its
    /// receiver first. Refuses a call through a prefix dotty's `desugarIdent` does not make.
    pub fn gen_js_apply(&mut self, t: TNodeId, fun: TNodeId, args: &[TNodeId], stat: bool) -> Result<Tree> {
        let at = self.l.tpd.span(t);
        let member = self.l.tpd.sym(fun).expect("a called method");
        let owner = self.l.u.symbol(member).owner.expect("a member's class");
        let receiver = match *self.l.tpd.tree(fun) {
            T::Select { qualifier, .. } => Qualifier::Tree(qualifier),
            _ => match self.ident_prefix(fun) {
                Some(q) => q,
                None => return unsupported(at, "a call of a JS member of a path on Scala.js"),
            },
        };
        if self.is_non_native_js_class(owner) && !self.is_js_exposed(member) {
            let pos = self.pos_of(t);
            let mut all = vec![self.gen_qualifier(receiver)?];
            all.extend(self.gen_args(member, args)?);
            return self.apply_static(member, all, &pos);
        }
        let receiver = self.gen_receiver(receiver)?;
        let pos = self.pos_of(t);
        let args = self.gen_js_args(member, args, &pos)?;
        self.gen_js_call(JsCall { at, pos, member, receiver, args }, stat)
    }

    /// Generates super call `t` of `fun` on `this` tree `qual` with `args` in a non-native JS
    /// class (dotty's `genJSSuperCall`): a method of `Object` or a private method as a Scala call,
    /// else a JS call through the contextual JS class value, of a nested super class, or the
    /// constructor of the super class.
    pub fn gen_js_super_call(
        &mut self,
        t: TNodeId,
        (fun, qual): (TNodeId, TNodeId),
        args: &[TNodeId],
        stat: bool,
    ) -> Result<Tree> {
        let (at, pos) = (self.l.tpd.span(t), self.pos_of(t));
        let member = self.l.tpd.sym(fun).expect("a called method");
        let owner = self.l.u.symbol(member).owner.expect("a member's class");
        let receiver = Box::new(self.gen_expr(qual)?);
        if self.l.u.binary_name(owner) == tasty::defn::OBJECT {
            let args = self.gen_args(member, args)?;
            return self.apply_method(*receiver, member, args, &pos);
        }
        if self.is_non_native_js_class(owner) && !self.is_js_exposed(member) {
            let args = std::iter::once(*receiver).chain(self.gen_args(member, args)?).collect();
            return self.apply_static(member, args, &pos);
        }
        let super_class = match self.contextual_js_class.take() {
            Some(value) => Box::new(value),
            None => {
                let superclass = self.superclass(self.class.expect("a class"));
                Box::new(self.load_js_constructor(superclass, at, &pos)?)
            }
        };
        let args = self.gen_js_args(member, args, &pos)?;
        let receiver = JsReceiver::Super { super_class, receiver };
        self.gen_js_call(JsCall { at, pos, member, receiver, args }, stat)
    }

    /// Generates call `c` of a member of a JS type as its calling convention says (dotty's
    /// `genApplyJSMethodGeneric`), its result unboxed to the member's type in an expression.
    pub fn gen_js_call(&mut self, c: JsCall, stat: bool) -> Result<Tree> {
        let JsCall { at, pos, member, receiver, mut args } = c;
        let tree = |kind| Tree::new(kind, pos.clone());
        let boxed = match self.convention(member, at)? {
            Convention::Unary(op) => tree(TreeKind::JsUnaryOp {
                op,
                lhs: Box::new(self.rule_out_global_scope(receiver, at, &pos)),
            }),
            Convention::Binary(op) => {
                let lhs = Box::new(self.rule_out_global_scope(receiver, at, &pos));
                tree(TreeKind::JsBinaryOp { op, lhs, rhs: Box::new(no_spread(args.remove(0), at)?) })
            }
            Convention::Call => {
                let fun = Box::new(self.rule_out_global_scope(receiver, at, &pos));
                let owner = self.l.u.symbol(member).owner.expect("a member's class");
                let linearization = self.l.u.linearization(owner);
                match linearization.iter().any(|&b| self.l.is_known(b, Known::JsThisFunction)) {
                    true => {
                        let method = Box::new(string(THIS_FUNCTION_CALL, &pos));
                        tree(TreeKind::JsMethodApply { receiver: fun, method, args })
                    }
                    false => tree(TreeKind::JsFunctionApply { fun, args }),
                }
            }
            Convention::Property(name) => {
                let name = self.js_name_tree(&name, &pos)?;
                let lhs = self.select_or_global_ref(receiver, name, at, &pos)?;
                get_or_assign(lhs, args, at, &pos)?
            }
            Convention::BracketAccess => {
                let key = no_spread(args.remove(0), at)?;
                let lhs = self.select_or_global_ref(receiver, key, at, &pos)?;
                get_or_assign(lhs, args, at, &pos)?
            }
            Convention::BracketCall => {
                let method = no_spread(args.remove(0), at)?;
                self.method_apply_or_global_ref_apply(receiver, method, args, (at, &pos))?
            }
            Convention::Method(name) => {
                let name = self.js_name_tree(&name, &pos)?;
                self.method_apply_or_global_ref_apply(receiver, name, args, (at, &pos))?
            }
        };
        if stat {
            return Ok(boxed);
        }

        let result = self.js_erased_method(member).1;
        let getter = self.l.u.symbol(member).kind != tasty::Kind::Def;
        match result {
            Erased::Class(c) if c == tasty::defn::BOXED_UNIT && getter => {
                Ok(Tree::block(vec![boxed, tree(TreeKind::Undefined)], pos.clone()))
            }
            result => self.js_unbox(boxed, &result, pos),
        }
    }

    /// Unboxes `value`, a JS value, to erased type `to` (dotty's `unbox`); refuses a value class.
    pub fn js_unbox(&mut self, value: Tree, to: &Erased, pos: Position) -> Result<Tree> {
        match to {
            Erased::Unit => Ok(value),
            Erased::Value(name, _) => self.js_unbox_value(value, name, &pos),
            to => {
                let tpe = self.ir_type(to)?;
                match to {
                    Erased::Prim(_) => {
                        Ok(Tree::new(TreeKind::AsInstanceOf { expr: Box::new(value), tpe }, pos))
                    }
                    _ => self.as_instance_of(value, &tpe, pos),
                }
            }
        }
    }
}

/// Reads `lhs`, or assigns the only one of `args` to it.
fn get_or_assign(lhs: Tree, args: Vec<TreeOrJsSpread>, at: Span, pos: &Position) -> Result<Tree> {
    let mut args = args.into_iter();
    match (args.next(), args.next()) {
        (None, _) => Ok(lhs),
        (Some(value), None) => {
            let rhs = Box::new(no_spread(value, at)?);
            Ok(Tree::new(TreeKind::Assign { lhs: Box::new(lhs), rhs }, pos.clone()))
        }
        _ => unsupported(at, "a JS property access of more than one argument"),
    }
}

/// The tree of argument `arg`; refuses a spread (dotty asserts none).
fn no_spread(arg: TreeOrJsSpread, at: Span) -> Result<Tree> {
    match arg {
        TreeOrJsSpread::Tree(t) => Ok(t),
        TreeOrJsSpread::Spread { .. } => unsupported(at, "a spread argument of a JS operator or property"),
    }
}

/// Builds string literal `s` at `pos`.
fn string(s: &str, pos: &Position) -> Tree {
    Tree::new(TreeKind::StringLiteral(Utf16String::from(s)), pos.clone())
}
