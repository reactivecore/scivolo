package macrolib

import scala.quoted.*

/** Macros whose quotes define local classes with members of the spliced type `V`. */
object SplicedMembers:
  inline def overload[V](v: V): String = ${ overloadImpl[V]('v) }

  def overloadImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
    '{
      class Box { def f(a: V): String = "V"; def f(a: (Int, String)): String = "T" }
      new Box().f($v) + new Box().f((1, "y"))
    }

  inline def shaped[V](v: V): String = ${ shapedImpl[V]('v) }

  def shapedImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
    '{
      class Box { def f(a: V): String = "V"; def f(a: (Int, String)): String = "T" }
      val o: Option[V] = None
      new Box().f($v) + new Box().f((1, "y")) + o.size
    }

  inline def param[V](v: V): String = ${ paramImpl[V]('v) }

  def paramImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
    '{
      class B { def f(a: V): String = { val b: V = a; List[V](b, a).toString } }
      new B().f($v)
    }

  inline def cell[V](v: V): String = ${ cellImpl[V]('v) }

  def cellImpl[V: Type](v: Expr[V])(using Quotes): Expr[String] =
    '{
      class Cell(val x: V) { def get: V = x }
      new Cell($v).get.toString
    }
