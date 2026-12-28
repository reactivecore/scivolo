package lib
import scala.compiletime.summonFrom
import scala.quoted.*

trait Tag[A] { def s: String }
def tag[A](x: String): Tag[A] = new Tag[A] { def s = x }

object Blocks {
  inline def of[A]: String = summonFrom { case t: Tag[A] => t.s; case _ => "none" }

  inline def alone(n: Int): String = { class Top(val i: Int); of[Top] + new Top(n).i }
  inline def withObject(n: Int): String = {
    class Top(val i: Int)
    object Top { given Tag[Top] = tag("lib" + n) }
    of[Top] + new Top(n).i
  }
  inline def objectFirst: String = { object Top { given Tag[Top] = tag("first") }; class Top; of[Top] }
  inline def nested(inline x: Any): String = {
    class Top
    val a = { class Top; object Top { given Tag[Top] = tag("nested") }; of[Top] }
    a + of[Top] + x + x
  }

  inline def quoted(inline x: String): String = ${ quotedImpl('x) }
  def quotedImpl(x: Expr[String])(using Quotes): Expr[String] = '{
    val a = { class Top; object Top { given Tag[Top] = tag("quoted") }; of[Top] }
    val b = { object Top { given Tag[Top] = tag("typed") }; class Top; summon[Tag[Top]].s }
    a + b + $x
  }
}
