// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeBodyBuilder.scala
//   compiler/src/dotty/tools/dotc/transform/InterceptedMethods.scala
//! Universal equality and hashes of references (dotty's `genEqEqPrimitive`, `InterceptedMethods`'s
//! `poundPoundValue`).

use super::body::Body;
use super::cond::{Test, jump_zero};
use super::{Gen, unsupported};
use classfile::{Invoke, Label};
use lower::Result;
use lower::backend::equality::{EqEq, boxed_hashed, eq_eq};
use names::nme;
use tasty::Erased;
use tasty::defn::PrimitiveClass;
use typer::tpd::{TNodeId, Tree};

const OBJECTS: (&str, &str) = ("java/lang/Object", "(Ljava/lang/Object;Ljava/lang/Object;)Z");

impl Gen<'_, '_> {
    /// Jumps to `success` if `left == right` holds for references, else to `failure`; falls
    /// through to `fall`.
    pub fn eq_eq(
        &mut self,
        b: &mut Body,
        (left, right): (TNodeId, TNodeId),
        labels: [Label; 3],
    ) -> Result<()> {
        let [success, failure, fall] = labels;
        let decision = eq_eq(self.l, left, right, false)?;
        if let EqEq::IsNull(operand) = decision {
            self.expr(b, operand)?;
            jump_zero(b, true, Test::Eq, success, failure, fall);
            return Ok(());
        }

        self.expr(b, left)?;
        self.expr(b, right)?;
        let (style, class, descriptor) = match decision {
            EqEq::Boxes(_) => (Invoke::Static, "scala/runtime/BoxesRunTime", OBJECTS.1),
            EqEq::Equals => (Invoke::Virtual, OBJECTS.0, "(Ljava/lang/Object;)Z"),
            _ => (Invoke::Static, "java/util/Objects", OBJECTS.1),
        };
        b.code.invoke(style, b.pool, class, nme::EQUALS, descriptor);
        jump_zero(b, false, Test::Ne, success, failure, fall);
        Ok(())
    }

    /// `##` call `t`: `0` of `null`, `Statics.longHash`, `doubleHash` or `floatHash` of a boxed
    /// `Long`, `Double` or `Float`, else `Statics.anyHash`; `None` for another call.
    pub fn hash(&mut self, b: &mut Body, t: TNodeId) -> Result<Option<i32>> {
        let Tree::Apply { fun, args } = *self.l.tpd.tree(t) else { return Ok(None) };
        let Some(m) = self.l.tpd.sym(fun).filter(|&m| self.l.u.symbol(m).name == nme::HASHHASH) else {
            return Ok(None);
        };
        let owner = self.l.u.symbol(m).owner.map(|o| self.l.u.binary_name(o));
        let (Tree::Select { qualifier, .. }, true, true) = (
            self.l.tpd.tree(fun).clone(),
            self.l.tpd.items(args).is_empty(),
            matches!(owner.as_deref(), Some("scala.Any" | "java.lang.Object")),
        ) else {
            return unsupported(self.l.tpd.span(t), "this `##` on the JVM");
        };
        let statics = "scala/runtime/Statics";
        match lower::erased_type(self.l, qualifier) {
            Erased::Null => b.code.int(b.pool, 0),
            Erased::Prim(_) | Erased::Unit => {
                return unsupported(self.l.tpd.span(t), "`##` of a primitive value");
            }
            _ => match boxed_hashed(self.l, qualifier) {
                Some((class, value)) => {
                    let name = match *class {
                        PrimitiveClass::LONG => nme::LONG_HASH,
                        PrimitiveClass::DOUBLE => nme::DOUBLE_HASH,
                        _ => nme::FLOAT_HASH,
                    };
                    let d = format!("({})I", char::from(class.descriptor));
                    self.expr(b, value)?;
                    b.code.invoke(Invoke::Static, b.pool, statics, name, &d);
                }
                None => {
                    self.expr(b, qualifier)?;
                    b.code.invoke(Invoke::Static, b.pool, statics, nme::ANY_HASH, "(Ljava/lang/Object;)I");
                }
            },
        }
        Ok(Some(1))
    }
}
