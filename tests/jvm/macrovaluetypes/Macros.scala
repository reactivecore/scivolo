/** A value a macro defines with the type of an expression, a type member of a given or of an argument. */
import scala.quoted.*
class Spec[+E](val n: String)
trait Test[In] { type Out; def apply(l: String, in: => In): Out }
object Test {
  type WithOut[In, O] = Test[In] { type Out = O }
  implicit def plain[A]: WithOut[A, Spec[A]] = new Test[A] { type Out = Spec[A]; def apply(l: String, in: => A) = new Spec(l) }
}
trait Box { type T; def v: T }
class IntBox extends Box { type T = Int; def v = 1 }
def intBox: IntBox = new IntBox
def content(b: Box): Option[b.T] = Some(b.v)
object Tests {
  def test[In](l: String)(in: => In)(implicit t: Test[In]): t.Out = t(l, in)
  transparent inline def named(inline spec: Any): Any = ${ namedImpl('spec) }
  def namedImpl(spec: Expr[Any])(using Quotes): Expr[Any] = {
    import quotes.reflect.*
    def inner(t: Term): Term = t match { case Inlined(_, Nil, e) => inner(e); case Block(Nil, e) => inner(e); case e => e }
    val term = inner(spec.asTerm)
    val s = Symbol.newVal(Symbol.spliceOwner, "spec0", term.tpe, Flags.EmptyFlags, Symbol.noSymbol)
    Block(List(ValDef(s, Some(term.changeOwner(s)))), Ref(s)).asExpr
  }
}
