// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The arguments of calls of JS members (dotty's `genActualJSArgs`, `genJSRepeatedParam`,
//! `isJSDefaultParam`, `genJSArrayToVarArgs`).

use super::args::{RUNTIME_PACKAGE, SEQ};
use super::{Gen, ir};
use lower::Result;
use names::name_kinds::{DEFAULT_GETTER, DEFAULT_GETTER_INIT};
use sjsir::{
    ApplyFlags, ClassName, MethodIdent, MethodName, Position, SimpleMethodName, Tree, TreeKind,
    TreeOrJsSpread, Type, TypeRef,
};
use tasty::{Erased, SymbolId};
use typer::tpd::{TNodeId, Tree as T};

/// The method of `RUNTIME_PACKAGE` converting a sequence to a JS array.
const TO_JS_VAR_ARGS: &str = "toJSVarArgs";
/// The method of `RUNTIME_PACKAGE` converting a JS array to a sequence.
const TO_SCALA_VAR_ARGS: &str = "toScalaVarArgs";
const JS_ARRAY: &str = "scala.scalajs.js.Array";
const NIL: &str = "scala.collection.immutable.Nil";

/// Tells whether `name` is the name of a default getter of a constructor, `<init>$default$N` or
/// encoded.
pub fn is_constructor_default_getter(name: &str) -> bool {
    [DEFAULT_GETTER_INIT, names::nme::CONSTRUCTOR]
        .iter()
        .any(|p| name.strip_prefix(p).is_some_and(|rest| rest.starts_with(DEFAULT_GETTER)))
}

impl Gen<'_, '_> {
    /// Generates the arguments `args` of a call of JS member `m` (dotty's `genActualJSArgs`): each
    /// boxed to a JS value, the elements of an array literal passed to a repeated parameter one by
    /// one, `Nil` as none, another sequence spread, a value class's value as an instance of its
    /// class; a default argument is left out at the end and `undefined` at the call's position
    /// `pos` before another.
    pub fn gen_js_args(
        &mut self,
        m: SymbolId,
        args: &[TNodeId],
        pos: &Position,
    ) -> Result<Vec<TreeOrJsSpread>> {
        self.gen_js_args_but(m, args, &[], pos)
    }

    /// `gen_js_args` without the arguments `skipped` marks, the captures of a nested JS class's
    /// constructor.
    pub fn gen_js_args_but(
        &mut self,
        m: SymbolId,
        args: &[TNodeId],
        skipped: &[bool],
        pos: &Position,
    ) -> Result<Vec<TreeOrJsSpread>> {
        let repeated = self.repeated_params(m);
        let params = self.l.u.erased_method_value(m).0;
        let mut out = Vec::new();
        for (i, &a) in args.iter().enumerate() {
            if skipped.get(i).copied().unwrap_or(false) {
                continue;
            }
            if self.is_js_default_param_call(a) {
                out.push(Err(pos.clone()));
                continue;
            }
            match (repeated.get(i).copied().unwrap_or(false), params.get(i)) {
                (true, _) => out.extend(self.gen_js_repeated(a)?.into_iter().map(Ok)),
                (false, Some(e @ Erased::Value(..))) => {
                    let value = self.gen_expr(a)?;
                    out.push(Ok(TreeOrJsSpread::Tree(self.js_boxed(value, e, pos)?)));
                }
                (false, _) => out.push(Ok(TreeOrJsSpread::Tree(self.gen_js_boxed(a)?))),
            }
        }

        while matches!(out.last(), Some(Err(_))) {
            out.pop();
        }
        let undefined = |pos| TreeOrJsSpread::Tree(Tree::new(TreeKind::Undefined, pos));
        Ok(out.into_iter().map(|a| a.unwrap_or_else(undefined)).collect())
    }

    /// Generates argument `a` of a repeated parameter (dotty's `genJSRepeatedParam`): the elements
    /// of a wrapped array literal, none of `Nil`, else the sequence spread as a JS array.
    fn gen_js_repeated(&mut self, a: TNodeId) -> Result<Vec<TreeOrJsSpread>> {
        if let Some((_, literal, _)) = self.wrapped_literal(a) {
            let T::SeqLiteral { elems, .. } = *self.l.tpd.tree(literal) else { unreachable!("a literal") };
            let elems = self.l.tpd.items(elems).to_vec();
            return elems.into_iter().map(|e| Ok(TreeOrJsSpread::Tree(self.gen_js_boxed(e)?))).collect();
        }
        if matches!(self.l.tpd.tree(a), T::Ident { .. })
            && self.l.tpd.sym(a).is_some_and(|s| self.l.u.is_module(s) && self.l.u.full_name(s) == NIL)
        {
            return Ok(Vec::new());
        }
        let pos = self.pos_of(a);
        let seq = self.gen_expr(a)?;
        let simple = ir(SimpleMethodName::new(TO_JS_VAR_ARGS))?;
        let params = vec![TypeRef::Class(ir(ClassName::new(SEQ))?)];
        let name = ir(MethodName::new(simple, params, TypeRef::Class(ir(ClassName::new(JS_ARRAY))?)))?;
        let receiver =
            Box::new(Tree::new(TreeKind::LoadModule(ir(ClassName::new(RUNTIME_PACKAGE))?), pos.clone()));
        let method = MethodIdent { name, pos: pos.clone() };
        let kind = TreeKind::Apply {
            flags: ApplyFlags::default(),
            receiver,
            method,
            args: vec![seq],
            tpe: Type::Any,
        };
        let items = Tree::new(kind, pos.clone());
        Ok(vec![TreeOrJsSpread::Spread { items, pos }])
    }

    /// Generates `a` boxed to a JS value (dotty's `box`): a unit followed by `undefined`, the
    /// a value class's value as an instance of its class, the other values as they are.
    fn gen_js_boxed(&mut self, a: TNodeId) -> Result<Tree> {
        let value = self.gen_expr(a)?;
        match lower::erased_type(self.l, a) {
            e @ Erased::Value(..) => {
                let pos = self.pos_of(a);
                self.js_boxed(value, &e, &pos)
            }
            Erased::Unit => {
                let pos = self.pos_of(a);
                Ok(Tree::block(vec![value, Tree::new(TreeKind::Undefined, pos.clone())], pos))
            }
            _ => Ok(value),
        }
    }

    /// Tells whether `a` calls the getter of a default argument of a JS member, refers to a
    /// local such a call was lifted to, or is such a call or reference boxed as a `Unit`,
    /// `{ f$default$2; BoxedUnit.UNIT }` (dotty's collapsed `Block` of `genStatOrExpr`).
    pub fn is_js_default_param_call(&mut self, a: TNodeId) -> bool {
        match *self.l.tpd.tree(a) {
            T::Ident { .. } => {
                return self.l.tpd.sym(a).is_some_and(|s| self.undefined_default_params.contains(&s));
            }
            T::Block { stats, expr } => {
                let &[stat] = self.l.tpd.items(stats) else { return false };
                let unit = self.l.tpd.sym(expr).is_some_and(|s| self.l.is_boxed_unit_value(s));
                return unit && self.is_js_default_param_call(stat);
            }
            _ => {}
        }
        let T::Apply { fun, .. } = *self.l.tpd.tree(a) else { return false };
        let fun = self.called_fun(fun);
        self.l.tpd.sym(fun).is_some_and(|m| self.is_js_default_param(m))
    }

    /// Tells whether `m` is the getter of a default argument that JS supplies (dotty's
    /// `isJSDefaultParam`): of the constructor of a JS class, of a member of a native JS type or
    /// JS trait, of an exposed method of a non-native JS class, or of a native JS def of a Scala
    /// object.
    pub fn is_js_default_param(&mut self, m: SymbolId) -> bool {
        let name = self.l.u.symbol(m).name.clone();
        let Some((method, _)) = name.split_once(DEFAULT_GETTER) else { return false };
        let Some(owner) = self.l.u.symbol(m).owner else { return false };
        if is_constructor_default_getter(&name) {
            return self.l.u.companion_class(owner).is_some_and(|c| self.is_js_type(c));
        }
        if self.is_non_native_js_class(owner) {
            let methods = self.l.u.decl(owner, method).unwrap_or_default();
            return methods.into_iter().any(|a| self.is_js_exposed(a));
        }
        match self.is_js_type(owner) {
            true => self.is_native_js(owner) || self.l.u.is_trait(owner),
            false => self.l.u.is_module_class(owner) && self.is_of_native_def(m),
        }
    }

    /// Converts JS array `arr` to a sequence (dotty's `genJSArrayToVarArgs`).
    pub fn gen_js_array_to_var_args(&mut self, arr: Tree, pos: &Position) -> Result<Tree> {
        let simple = ir(SimpleMethodName::new(TO_SCALA_VAR_ARGS))?;
        let params = vec![TypeRef::Class(ir(ClassName::new(JS_ARRAY))?)];
        let name = ir(MethodName::new(simple, params, TypeRef::Class(ir(ClassName::new(SEQ))?)))?;
        let receiver =
            Box::new(Tree::new(TreeKind::LoadModule(ir(ClassName::new(RUNTIME_PACKAGE))?), pos.clone()));
        let method = MethodIdent { name, pos: pos.clone() };
        let tpe = Type::Class { name: ir(ClassName::new(SEQ))?, nullable: true, exact: false };
        let kind = TreeKind::Apply { flags: ApplyFlags::default(), receiver, method, args: vec![arr], tpe };
        Ok(Tree::new(kind, pos.clone()))
    }
}
