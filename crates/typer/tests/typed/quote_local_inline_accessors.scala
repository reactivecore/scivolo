package p

import scala.quoted.*

object Obj:
  private val pv: Int = 1
  private def pd: Int = 2

  def m(using Quotes): Expr[Int] =
    inline def li = '{ pv + pd }
    li
