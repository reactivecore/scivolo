package macrolib

import scala.quoted.*

/** A macro whose quote defines a local class with a method of the spliced type `V` beside one of
 *  `(Int, String)`. */
object SplicedMembers:
  inline def overload[V](v: V): String = ${ overloadImpl[V]('v) }

  def overloadImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
    '{
      class Box { def f(a: V): String = "V"; def f(a: (Int, String)): String = "T" }
      new Box().f($v) + new Box().f((1, "y"))
    }
