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

  /** A type quote without holes, for `unpickleType`. */
  inline def isStrings(inline x: Any): Boolean = ${ isStringsImpl('x) }

  def isStringsImpl(x: Expr[Any])(using q: Quotes): Expr[Boolean] = {
    import q.reflect.*
    Expr(x.asTerm.tpe <:< TypeRepr.of(using Type.of[Map[String, List[String]]]))
  }

  /** A type quote with a type hole. */
  inline def isListOf[T](inline x: Any): Boolean = ${ isListOfImpl[T]('x) }

  def isListOfImpl[T: Type](x: Expr[Any])(using q: Quotes): Expr[Boolean] = {
    import q.reflect.*
    Expr(x.asTerm.tpe <:< TypeRepr.of(using Type.of[List[T]]))
  }

  /** A quote with two type holes and term holes. */
  inline def entry[K, V](inline k: K, inline v: V): Map[K, V] = ${ entryImpl[K, V]('k, 'v) }

  def entryImpl[K: Type, V: Type](k: Expr[K], v: Expr[V])(using Quotes): Expr[Map[K, V]] =
    '{ val value: V = $v; Map[K, V](($k, value)) }
}
