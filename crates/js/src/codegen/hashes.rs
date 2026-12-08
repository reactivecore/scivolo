// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/InterceptedMethods.scala
//! Hashes of values, `x.##` (dotty's `InterceptedMethods.poundPoundValue`).

use super::Gen;
use super::equality::StaticMethod;
use lower::Result;
use names::nme;
use sjsir::{Position, Tree, TreeKind};
use tasty::Erased;
use tasty::defn::PrimitiveClass as P;
use typer::tpd::{TNodeId, Tree as T};

/// The class of the hash methods.
const STATICS: &str = "scala.runtime.Statics";

impl Gen<'_, '_> {
    /// Generates `receiver.##`: `0` of `null`, `Statics.longHash`, `doubleHash` or `floatHash` of
    /// a `Long`, `Double` or `Float`, else `Statics.anyHash`.
    pub fn gen_hash(&mut self, receiver: TNodeId, pos: Position) -> Result<Tree> {
        if lower::erased_type(self.l, receiver) == Erased::Null {
            return Ok(Tree::new(TreeKind::IntLiteral(0), pos));
        }
        let value = self.boxed_value(receiver);
        let (name, param) = match self.primitive_class(value) {
            Some(p @ &P::LONG) => (nme::LONG_HASH, Erased::Prim(p)),
            Some(p @ &P::DOUBLE) => (nme::DOUBLE_HASH, Erased::Prim(p)),
            Some(p @ &P::FLOAT) => (nme::FLOAT_HASH, Erased::Prim(p)),
            _ => (nme::ANY_HASH, Erased::Class(tasty::defn::OBJECT.to_owned())),
        };
        let arg = match param {
            Erased::Prim(_) => self.gen_expr(value)?,
            _ => self.gen_expr(receiver)?,
        };
        let method = StaticMethod { class: STATICS, name, params: &[param], result: &Erased::Prim(&P::INT) };
        method.apply(vec![arg], &pos)
    }

    /// Determines the value `t` boxes, else `t`.
    fn boxed_value(&mut self, t: TNodeId) -> TNodeId {
        let T::Apply { fun, args } = *self.l.tpd.tree(t) else { return t };
        let (&[value], Some(m)) = (self.l.tpd.items(args), self.l.tpd.sym(fun)) else { return t };
        if self.l.is_box(m) { value } else { t }
    }

    /// Determines the primitive class `t`'s type names, not through an alias.
    fn primitive_class(&mut self, t: TNodeId) -> Option<&'static P> {
        let tpe = self.l.u.widen(self.l.tpd.tpe(t));
        let class = self.l.u.class_symbol(tpe).filter(|_| self.l.u.dealias(tpe) == tpe)?;
        self.l.u.primitive_class(class)
    }
}
