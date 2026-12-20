// Transparent macros called in the expansion of transparent inline methods of a library (#1166).
package transparentmacros

import scala.deriving.Mirror
import scala.quoted.*

object Inner {
  transparent inline def next(x: Int): Int = ${ nextImpl('x) }
  def nextImpl(x: Expr[Int])(using Quotes): Expr[Int] = '{ $x + 1 }

  transparent inline def toTuple[S <: Product](using m: Mirror.ProductOf[S]): S => Tuple = ${ toTupleImpl[S]('m) }
  def toTupleImpl[S <: Product: Type](m: Expr[Mirror.ProductOf[S]])(using Quotes): Expr[S => Tuple] = m match {
    case '{ type a <: Tuple; $m: Mirror.ProductOf[S] { type MirroredElemTypes = `a` } } =>
      '{ val f: S => a = Tuple.fromProductTyped(_)(using $m); f }
  }
}

object Outer {
  transparent inline def next(x: Int): Int = Inner.next(x)
  transparent inline def spliced(x: Int): Int = ${ splicedImpl('x) }
  def splicedImpl(x: Expr[Int])(using Quotes): Expr[Int] = '{ Inner.next($x * 2) }

  transparent inline def toTuple[S <: Product](using m: Mirror.ProductOf[S]): Any = ${ toTupleImpl[S]('m) }
  def toTupleImpl[S <: Product: Type](m: Expr[Mirror.ProductOf[S]])(using Quotes): Expr[Any] =
    '{ Inner.toTuple[S](using $m) }
}
