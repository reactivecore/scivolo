package legacy

import scala.quoted.*

object Here:
  inline def line: Int = ${ lineImpl }
  def lineImpl(using q: Quotes): Expr[Int] = Expr(q.reflect.Position.ofMacroExpansion.startLine + 1)
