package inc

import scala.quoted.*

object Mac:
  inline def shout(inline s: String): String = ${ shoutImpl('s) }
  // Another body, same signature.
  def shoutImpl(s: Expr[String])(using Quotes): Expr[String] = Expr(s.valueOrAbort + "!")
