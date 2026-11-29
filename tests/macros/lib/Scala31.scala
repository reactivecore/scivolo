package scala31

import scala.quoted.*

/** Macros whose quotes Scala 3.1 pickles for `unpickleExpr`: a term hole with an argument. */
object Scala31 {
  inline def plusOne(inline x: Int): Int = ${ plusOneImpl('x) }

  def plusOneImpl(x: Expr[Int])(using Quotes): Expr[Int] =
    '{ val y = $x; ${ inc('y) } * 10 }

  def inc(e: Expr[Int])(using Quotes): Expr[Int] = '{ $e + 1 }

  inline def single[T](inline x: T): List[T] = ${ singleImpl[T]('x) }

  def singleImpl[T: Type](x: Expr[T])(using Quotes): Expr[List[T]] = '{ List[T]($x) }
}
