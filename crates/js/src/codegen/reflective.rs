// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Calls of `selectDynamic` and `applyDynamic` of `scala.reflect.Selectable` (dotty's
//! `genReflectiveCall`): a call of the reflective proxy of the named method on the selected value.

use super::encode::{ir_type, signature_type_ref};
use super::{Gen, ir, unsupported};
use lower::{Known, Result};
use names::nme;
use sjsir::{
    ApplyFlags, ClassName, MethodIdent, MethodName, SimpleMethodName, Tree, TreeKind, Type, TypeRef,
};
use syntax::ast::constant::Constant;
use typer::tpd::{TNodeId, Tree as T};

/// The method of `scala.reflect.Selectable` returning the value reflective calls go to.
const SELECTED_VALUE: &str = "selectedValue";

impl Gen<'_, '_> {
    /// Generates call `t` of `fun` with `args` if it is `x.selectDynamic("m")` or
    /// `x.applyDynamic("m", classOf[P]...)(a...)` of `scala.reflect.Selectable`, as Scala's
    /// structural types `x.m` and `x.m(a)` become: `x.selectedValue.m(a)` through the reflective
    /// proxy of `m` with parameter types `P`; `None` for another call. Refuses a method name
    /// other than a string literal and parameter types or arguments not written out, e.g.
    /// `applyDynamic` called by the program with `args*`.
    pub fn gen_reflective_call(
        &mut self,
        t: TNodeId,
        fun: TNodeId,
        args: &[TNodeId],
    ) -> Result<Option<Tree>> {
        let T::Select { qualifier, .. } = *self.l.tpd.tree(fun) else { return Ok(None) };
        let Some(m) = self.l.tpd.sym(fun) else { return Ok(None) };
        let selectable =
            self.l.u.symbol(m).owner.is_some_and(|o| self.l.is_known(o, Known::ReflectiveSelectable));
        let name = self.l.u.symbol(m).name.clone();
        if !selectable || ![nme::SELECT_DYNAMIC, nme::APPLY_DYNAMIC].contains(&name.as_str()) {
            return Ok(None);
        }
        let span = self.l.tpd.span(t);
        let pos = self.pos_of(t);
        let method = match args.first().map(|&a| self.l.tpd.tree(a)) {
            Some(T::Literal { value: Constant::String(s) }) => tasty::encode(&String::from_utf16_lossy(s)),
            _ => {
                return unsupported(
                    span,
                    "a reflective call of a method named other than by a literal on Scala.js",
                );
            }
        };
        let (mut param_refs, mut actuals) = (Vec::new(), Vec::new());
        if name == nme::APPLY_DYNAMIC {
            let (Some(classes), Some(values)) =
                (self.literal_elems(args.get(1)), self.literal_elems(args.get(2)))
            else {
                return unsupported(span, "a reflective call of arguments not written out on Scala.js");
            };
            for (class, value) in classes.into_iter().zip(values) {
                let T::ClassLiteral { tpe } = *self.l.tpd.tree(class) else {
                    return unsupported(
                        span,
                        "a reflective call of parameter types other than literals on Scala.js",
                    );
                };
                let erased = self.l.u.erase_boxed(tpe);
                let arg = self.gen_expr(value)?;
                let arg_pos = arg.pos.clone();
                actuals.push(self.as_instance_of(arg, &ir_type(&erased)?, arg_pos)?);
                param_refs.push(signature_type_ref(&erased)?);
            }
        }
        let receiver = self.gen_expr(qualifier)?;
        let object = TypeRef::Class(ir(ClassName::new(sjsir::OBJECT_CLASS))?);
        let selected = ir(MethodName::new(ir(SimpleMethodName::new(SELECTED_VALUE))?, Vec::new(), object))?;
        let selected = MethodIdent { name: selected, pos: pos.clone() };
        let kind = TreeKind::Apply {
            flags: ApplyFlags::default(),
            receiver: Box::new(receiver),
            method: selected,
            args: Vec::new(),
            tpe: Type::Any,
        };
        let value = Tree::new(kind, pos.clone());
        let proxy = MethodName::reflective_proxy(ir(SimpleMethodName::new(method))?, param_refs);
        let method = MethodIdent { name: proxy, pos: pos.clone() };
        let kind = TreeKind::Apply {
            flags: ApplyFlags::default(),
            receiver: Box::new(value),
            method,
            args: actuals,
            tpe: Type::Any,
        };
        Ok(Some(Tree::new(kind, pos)))
    }

    /// Lists the elements of the array literal a `ScalaRunTime` method wraps in `arg`, if it is
    /// one (dotty's `WrapArray(JavaSeqLiteral)`).
    fn literal_elems(&self, arg: Option<&TNodeId>) -> Option<Vec<TNodeId>> {
        let (_, literal, _) = self.wrapped_literal(*arg?)?;
        let T::SeqLiteral { elems, .. } = *self.l.tpd.tree(literal) else { return None };
        Some(self.l.tpd.items(elems).to_vec())
    }
}
