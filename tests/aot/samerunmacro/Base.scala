package samerun

import scala.quoted.*

/** Macros of the first run, beside a class both later runs use. */
case class Box[T](value: T)

object Base:
  inline def shout(inline s: String): String = ${ shoutImpl('s) }

  def shoutImpl(s: Expr[String])(using Quotes): Expr[String] =
    s.value match
      case Some(known) => Expr(known.toUpperCase)
      case None        => '{ $s.toUpperCase }

  inline def boxed[T](inline x: T): Box[T] = ${ boxedImpl('x) }

  def boxedImpl[T: Type](x: Expr[T])(using Quotes): Expr[Box[T]] = '{ Box($x) }
