// `Select.overloaded` among overloads a class and its base classes declare (#1178).
package macrooverloads

import scala.quoted.*

class POpt[S, T, A, B] {
  def andThen[C, D](o: POpt[A, B, C, D]): String = "Opt"
  def pick(x: Any): String = "any"
  def pick[X](x: List[X]): String = "list"
}
class PLens[S, T, A, B] extends POpt[S, T, A, B] {
  def andThen[C, D](o: PLens[A, B, C, D]): String = "Lens"
  def pick(x: Int, y: Any): String = "two"
}
class PIso[S, T, A, B] extends PLens[S, T, A, B] {
  def andThen[C, D](o: PIso[A, B, C, D]): String = "Iso"
  def pick(x: String): String = "string"
}

object Macros {
  inline def compose[S, A, C](l: PIso[S, S, A, A], inline o: POpt[A, A, C, C]): String =
    ${ composeImpl[S, A, C]('l, 'o) }

  def composeImpl[S: Type, A: Type, C: Type](l: Expr[PIso[S, S, A, A]], o: Expr[POpt[A, A, C, C]])(using
      Quotes
  ): Expr[String] = {
    import quotes.reflect.*
    val targs = List(TypeRepr.of[C], TypeRepr.of[C])
    Select.overloaded(l.asTerm, "andThen", targs, List(o.asTerm)).asExprOf[String]
  }

  inline def pick(l: PIso[Int, Int, Int, Int], inline x: Any): String = ${ pickImpl('l, 'x) }

  def pickImpl(l: Expr[PIso[Int, Int, Int, Int]], x: Expr[Any])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    Select.overloaded(l.asTerm, "pick", Nil, List(x.asTerm.underlyingArgument)).asExprOf[String]
  }
}
