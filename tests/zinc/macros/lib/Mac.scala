package m

import scala.quoted.*

object Mac:
  inline def name[T]: String = ${ nameImpl[T] }
  def nameImpl[T: Type](using Quotes): Expr[String] = Expr(Type.show[T])
