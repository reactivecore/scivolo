// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Calls of members of structural types through `scala.reflect.Selectable` (dotty's
//! `genReflectiveCall`).

use super::encode::{ir_type, signature_type_ref};
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{ApplyFlags, MethodIdent, MethodName, Position, SimpleMethodName, Tree, TreeKind, Type, TypeRef};
use syntax::ast::constant::Constant;
use typer::tpd::{TNodeId, Tree as T};

/// The simple name of `Selectable`'s method returning the value whose members it selects.
const SELECTED_VALUE: &str = "selectedValue";

impl Gen<'_, '_> {
    /// Generates `selectable.selectDynamic("x")` or `selectable.applyDynamic("f", classOf[A]..)(a..)`
    /// `t` with `args` (dotty's `genReflectiveCall`): a call of the reflective proxy `x` or
    /// `f(A..)` of `selectable.selectedValue`, each argument cast to its parameter's type.
    /// Refuses a name other than a string literal, and parameter classes or arguments other than
    /// those the compiler writes, `classOf` literals and the arguments themselves.
    pub fn gen_reflective_call(
        &mut self,
        t: TNodeId,
        receiver: TNodeId,
        args: &[TNodeId],
        select: bool,
        pos: Position,
    ) -> Result<Tree> {
        let span = self.l.tpd.span(t);
        let selectable = Box::new(self.gen_expr(receiver)?);
        let object = TypeRef::Class(ir(sjsir::ClassName::new(sjsir::OBJECT_CLASS))?);
        let simple = ir(SimpleMethodName::new(SELECTED_VALUE))?;
        let method = MethodIdent { name: ir(MethodName::new(simple, Vec::new(), object))?, pos: pos.clone() };
        let kind = TreeKind::Apply {
            flags: ApplyFlags::default(),
            receiver: selectable,
            method,
            args: Vec::new(),
            tpe: Type::Any,
        };
        let selected = Box::new(Tree::new(kind, pos.clone()));

        let name = match args.first().map(|&a| self.l.tpd.tree(a)) {
            Some(T::Literal { value: Constant::String(s) }) => String::from_utf16_lossy(s),
            _ => {
                return unsupported(
                    span,
                    "a reflective call of a name other than a string literal on Scala.js",
                );
            }
        };

        let (params, actual) = match (select, &args[1..]) {
            (true, _) => (Vec::new(), Vec::new()),
            (false, &[classes, values]) => {
                let (Some(classes), Some(values)) =
                    (self.varargs_elements(classes), self.varargs_elements(values))
                else {
                    return unsupported(
                        span,
                        "a reflective call of arguments other than literal ones on Scala.js",
                    );
                };
                self.reflective_args(span, &classes, &values)?
            }
            _ => return unsupported(span, "a reflective call of other arguments on Scala.js"),
        };

        let simple = ir(SimpleMethodName::new(tasty::encode(&name)))?;
        let method = MethodIdent { name: MethodName::reflective_proxy(simple, params), pos: pos.clone() };
        let kind = TreeKind::Apply {
            flags: ApplyFlags::default(),
            receiver: selected,
            method,
            args: actual,
            tpe: Type::Any,
        };
        Ok(Tree::new(kind, pos))
    }

    /// Generates the parameter types of the `classOf` literals `classes` of a reflective call and
    /// its arguments `values`, each cast to its parameter's type.
    fn reflective_args(
        &mut self,
        span: syntax::ast::Span,
        classes: &[TNodeId],
        values: &[TNodeId],
    ) -> Result<(Vec<TypeRef>, Vec<Tree>)> {
        if classes.len() != values.len() {
            return unsupported(
                span,
                "a reflective call of other arguments than parameter classes on Scala.js",
            );
        }
        let (mut params, mut actual) = (Vec::new(), Vec::new());
        for (&class, &value) in classes.iter().zip(values) {
            let T::ClassLiteral { tpe } = *self.l.tpd.tree(class) else {
                return unsupported(
                    span,
                    "a reflective call of parameter classes other than `classOf` on Scala.js",
                );
            };
            let erased = self.l.u.erase(tpe);
            let pos = self.pos_of(value);
            let generated = self.gen_expr(value)?;
            actual.push(self.as_instance_of(generated, &ir_type(&erased)?, pos)?);
            params.push(signature_type_ref(&erased)?);
        }
        Ok((params, actual))
    }

    /// Lists the elements of `t` if it wraps a sequence literal as varargs, `wrap(Array(x..))`.
    fn varargs_elements(&self, t: TNodeId) -> Option<Vec<TNodeId>> {
        let T::Apply { args, .. } = *self.l.tpd.tree(t) else { return None };
        let &[seq] = self.l.tpd.items(args) else { return None };
        let T::SeqLiteral { elems, .. } = *self.l.tpd.tree(seq) else { return None };
        Some(self.l.tpd.items(elems).to_vec())
    }
}
