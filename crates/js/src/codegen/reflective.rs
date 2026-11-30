// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Calls of members of structural types through `scala.reflect.Selectable` (dotty's
//! `genReflectiveCall`).

use super::encode::signature_type_ref;
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{ApplyFlags, MethodIdent, MethodName, Position, SimpleMethodName, Tree, TreeKind, Type, TypeRef};
use syntax::ast::constant::Constant;
use typer::tpd::{TNodeId, Tree as T};

/// The simple name of `Selectable`'s method returning the value whose members it selects.
const SELECTED_VALUE: &str = "selectedValue";
/// The method name standing for a name that is not a string literal (dotty's).
const ERRONEOUS: &str = "erroneous";
const NAME_NOT_LITERAL: &str = "The method name given to Selectable.selectDynamic or Selectable.applyDynamic must be a literal string. Other uses are not supported in Scala.js.";
const CLASS_NOT_LITERAL: &str = "The java.lang.Class[_] arguments passed to Selectable.applyDynamic must be literal classOf[T] expressions (typically compiler-generated). Other uses are not supported in Scala.js.";
const VARARGS_SPLICED: &str =
    "Passing the varargs of Selectable.applyDynamic with `: _*` is not supported in Scala.js.";

impl Gen<'_, '_> {
    /// Generates `selectable.selectDynamic("x")` or `selectable.applyDynamic("f", classOf[A]..)(a..)`
    /// `t` with `args` (dotty's `genReflectiveCall`): a call of the reflective proxy `x` or
    /// `f(A..)` of `selectable.selectedValue`, each argument cast to its parameter's type.
    /// Reports a name other than a string literal, parameter classes other than `classOf`
    /// literals and arguments passed as `xs*`, as dotty does.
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

        let Some(&first) = args.first() else {
            return unsupported(span, "a reflective call without a name on Scala.js");
        };
        let name = match self.l.tpd.tree(first) {
            T::Literal { value: Constant::String(s) } => String::from_utf16_lossy(s),
            _ => {
                self.l.report_error(self.l.tpd.span(first), NAME_NOT_LITERAL);
                ERRONEOUS.to_owned()
            }
        };

        let (params, actual) = match (select, &args[1..]) {
            (true, _) => (Vec::new(), Vec::new()),
            (false, &[classes, values]) => {
                match (self.varargs_elements(classes), self.varargs_elements(values)) {
                    (Some(classes), Some(values)) => self.reflective_args(&classes, &values)?,
                    _ => {
                        self.l.report_error(span, VARARGS_SPLICED);
                        (Vec::new(), Vec::new())
                    }
                }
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
        classes: &[TNodeId],
        values: &[TNodeId],
    ) -> Result<(Vec<TypeRef>, Vec<Tree>)> {
        let (mut params, mut types) = (Vec::new(), Vec::new());
        for &class in classes {
            let (to, param) = match *self.l.tpd.tree(class) {
                T::ClassLiteral { tpe } => {
                    let erased = self.l.u.erase_boxed(tpe);
                    (self.ir_type(&erased)?, signature_type_ref(&erased)?)
                }
                _ => {
                    self.l.report_error(self.l.tpd.span(class), CLASS_NOT_LITERAL);
                    (Type::Any, TypeRef::Class(ir(sjsir::ClassName::new(sjsir::OBJECT_CLASS))?))
                }
            };
            params.push(param);
            types.push(to);
        }
        let mut actual = Vec::new();
        for (&value, to) in values.iter().zip(&types) {
            let pos = self.pos_of(value);
            let generated = self.gen_expr(value)?;
            actual.push(self.as_instance_of(generated, to, pos)?);
        }
        Ok((params, actual))
    }

    /// Lists the elements of the array literal a `ScalaRunTime` method wraps in `t`, if it is one
    /// (dotty's `WrapArray(JavaSeqLiteral)`).
    fn varargs_elements(&self, t: TNodeId) -> Option<Vec<TNodeId>> {
        let (_, literal, _) = self.wrapped_literal(t)?;
        let T::SeqLiteral { elems, .. } = *self.l.tpd.tree(literal) else { return None };
        Some(self.l.tpd.items(elems).to_vec())
    }
}
