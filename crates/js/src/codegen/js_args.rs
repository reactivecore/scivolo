// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The arguments of calls of JS members (dotty's `genActualJSArgs`, `genJSRepeatedParam`).

use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{ApplyFlags, ClassName, MethodIdent, MethodName, SimpleMethodName, Tree, TreeKind, TreeOrJsSpread, Type, TypeRef};
use tasty::{Erased, SymbolId};
use typer::tpd::{TNodeId, Tree as T};

/// The object of Scala.js's runtime methods.
const RUNTIME_PACKAGE: &str = "scala.scalajs.runtime.package$";
/// The method of `RUNTIME_PACKAGE` converting a sequence to a JS array.
const TO_JS_VAR_ARGS: &str = "toJSVarArgs";
const SEQ: &str = "scala.collection.immutable.Seq";
const JS_ARRAY: &str = "scala.scalajs.js.Array";
/// The suffix of the getters of default arguments (`m$default$N`).
const DEFAULT_GETTER: &str = "$default$";

impl Gen<'_, '_> {
    /// Generates the arguments `args` of a call of JS member `m` (dotty's `genActualJSArgs`): each
    /// boxed to a JS value, the elements of an array literal passed to a repeated parameter one by
    /// one, another sequence spread. Refuses a default argument (dotty's `UndefinedParam`) and a
    /// value class.
    pub fn gen_js_args(&mut self, m: SymbolId, args: &[TNodeId]) -> Result<Vec<TreeOrJsSpread>> {
        let repeated = self.repeated_params(m);
        let mut out = Vec::new();
        for (i, &a) in args.iter().enumerate() {
            if self.is_default_getter_call(a) {
                return unsupported(self.l.tpd.span(a), "a default argument of a JS method on Scala.js");
            }
            match repeated.get(i).copied().unwrap_or(false) {
                true => out.extend(self.gen_js_repeated(a)?),
                false => out.push(TreeOrJsSpread::Tree(self.gen_js_boxed(a)?)),
            }
        }
        Ok(out)
    }

    /// Generates argument `a` of a repeated parameter (dotty's `genJSRepeatedParam`): the elements
    /// of a wrapped array literal, else the sequence spread as a JS array.
    fn gen_js_repeated(&mut self, a: TNodeId) -> Result<Vec<TreeOrJsSpread>> {
        if let Some((_, literal, _)) = self.wrapped_literal(a) {
            let T::SeqLiteral { elems, .. } = *self.l.tpd.tree(literal) else { unreachable!("a literal") };
            let elems = self.l.tpd.items(elems).to_vec();
            return elems.into_iter().map(|e| Ok(TreeOrJsSpread::Tree(self.gen_js_boxed(e)?))).collect();
        }
        let pos = self.pos_of(a);
        let seq = self.gen_expr(a)?;
        let simple = ir(SimpleMethodName::new(TO_JS_VAR_ARGS))?;
        let params = vec![TypeRef::Class(ir(ClassName::new(SEQ))?)];
        let name = ir(MethodName::new(simple, params, TypeRef::Class(ir(ClassName::new(JS_ARRAY))?)))?;
        let receiver = Box::new(Tree::new(TreeKind::LoadModule(ir(ClassName::new(RUNTIME_PACKAGE))?), pos.clone()));
        let method = MethodIdent { name, pos: pos.clone() };
        let kind = TreeKind::Apply { flags: ApplyFlags::default(), receiver, method, args: vec![seq], tpe: Type::Any };
        let items = Tree::new(kind, pos.clone());
        Ok(vec![TreeOrJsSpread::Spread { items, pos }])
    }

    /// Generates `a` boxed to a JS value (dotty's `box`): a unit followed by `undefined`, the
    /// other values as they are; refuses a value class.
    fn gen_js_boxed(&mut self, a: TNodeId) -> Result<Tree> {
        let value = self.gen_expr(a)?;
        match lower::erased_type(self.l, a) {
            Erased::Value(..) => unsupported(self.l.tpd.span(a), "a value class passed to JS on Scala.js"),
            Erased::Unit => {
                let pos = self.pos_of(a);
                Ok(Tree::block(vec![value, Tree::new(TreeKind::Undefined, pos.clone())], pos))
            }
            _ => Ok(value),
        }
    }

    /// Tells whether `a` calls the getter of a default argument.
    fn is_default_getter_call(&self, a: TNodeId) -> bool {
        let T::Apply { fun, .. } = *self.l.tpd.tree(a) else { return false };
        let fun = self.called_fun(fun);
        self.l.tpd.sym(fun).is_some_and(|m| self.l.u.symbol(m).name.contains(DEFAULT_GETTER))
    }
}
