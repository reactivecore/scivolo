// Transparent inline givens with a macro body, searched by `summonInline` and `summonFrom` (#1524).
package transparentmacrogivens

import scala.compiletime.summonInline
import scala.quoted.*

trait Show[T] { def show: String }
object Show extends ShowLow {
  transparent inline given mac: [T] => Show[T] = ${ impl[T] }

  def impl[T: Type](using Quotes): Expr[Show[T]] = {
    import quotes.reflect.*
    if TypeRepr.of[T] =:= TypeRepr.of[Int] then report.errorAndAbort("T is Int")
    val name = Expr(Type.show[T])
    '{ new Show[T] { def show = "mac " + $name } }
  }
}
trait ShowLow { given low: Show[Int] = new Show[Int] { def show = "low" } }

trait Rec[T] { def show: String }
object Rec {
  given Rec[Int] = new Rec[Int] { def show = "int" }
  transparent inline given rec: [T] => Rec[T] = ${ impl[T] }

  def impl[T: Type](using Quotes): Expr[Rec[T]] = {
    import quotes.reflect.*
    Type.of[T] match {
      case '[List[e]] =>
        Expr.summon[Rec[e]] match {
          case Some(r) => '{ new Rec[T] { def show = "list of " + $r.show } }
          case None    => report.errorAndAbort("no Rec of the element")
        }
      case _ => report.errorAndAbort("no list")
    }
  }
}

object Lib { inline def show[T]: String = summonInline[Show[T]].show }
