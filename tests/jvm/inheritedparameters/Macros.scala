import scala.collection.immutable.NumericRange
import scala.quoted.*

class Base(val step: Int)
class Sub(step: Int) extends Base(step + 10) {
  def next: Int = step + 1
  def same(that: Sub): Boolean = that.step == step
  def both(that: Sub): String = s"${that.step} $step ${this.step}"
}

object Macros {
  inline def own(): String = ${ ownImpl }
  def ownImpl(using Quotes): Expr[String] = {
    val sub = new Sub(2)
    Expr(s"${sub.step} ${sub.next} ${sub.same(new Sub(2))} ${sub.both(new Sub(5))}")
  }

  inline def range(): String = ${ rangeImpl }
  def rangeImpl(using Quotes): Expr[String] = {
    val r: Iterable[Char] = 'a' to 'e'
    r match {
      case n: NumericRange.Inclusive[Char @unchecked] => Expr(n.step.toInt.toString)
      case _                                          => Expr("other")
    }
  }
}
