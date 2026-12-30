// Inline givens whose expansion fails for `Int` (#1509).
package failingcandidates

import scala.compiletime.*
import scala.quoted.*

trait ByMacro[R] { def name: String }
object ByMacro {
  inline given derived: [R] => ByMacro[R] = ${ impl[R] }

  def impl[R: Type](using Quotes): Expr[ByMacro[R]] = {
    import quotes.reflect.*
    if TypeRepr.of[R] =:= TypeRepr.of[Int] then report.errorAndAbort("R is Int")
    '{ new ByMacro[R] { def name = "macro" } }
  }
}

trait ByError[R] { def name: String }
object ByError {
  inline given derived: [R] => ByError[R] = inline erasedValue[R] match {
    case _: Int => error("no ByError of Int")
    case _      => new ByError[R] { def name = "error" }
  }
}
