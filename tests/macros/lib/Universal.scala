package macrolib

import scala.quoted.*

/** The annotations of `Object` and `Any`, by `Symbol.annotations`. */
object Universal:
  inline def annotationCount: Int = ${ countImpl }

  def countImpl(using Quotes): Expr[Int] =
    import quotes.reflect.*
    Expr(TypeRepr.of[Object].typeSymbol.annotations.size + TypeRepr.of[Any].typeSymbol.annotations.size)
