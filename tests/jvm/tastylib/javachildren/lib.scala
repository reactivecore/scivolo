package mlib

import scala.quoted.*

object M:
  transparent inline def tnames[T]: String = ${ namesImpl[T] }

  def namesImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    Expr(TypeRepr.of[T].typeSymbol.children.map(_.fullName).mkString(","))
