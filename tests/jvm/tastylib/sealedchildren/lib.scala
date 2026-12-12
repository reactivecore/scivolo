import scala.quoted.*

object Children:
  transparent inline def names[T]: String = ${ namesImpl[T] }

  def namesImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(TypeRepr.of[T].typeSymbol.children.map(_.name).mkString(","))

  inline def refuseIfChildren[T]: Int = ${ refuseIfChildrenImpl[T] }

  def refuseIfChildrenImpl[T: Type](using Quotes): Expr[Int] =
    import quotes.reflect.*
    if TypeRepr.of[T].typeSymbol.children.nonEmpty then report.errorAndAbort("has children")
    Expr(0)
