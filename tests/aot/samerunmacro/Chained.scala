package samerun

import scala.quoted.*

/** A macro whose implementation calls a macro of Base.scala: the second run compiles it. */
object Chained:
  val greeting: String = Base.shout("hello")

  inline def greet(inline name: String): String = ${ greetImpl('name) }

  def greetImpl(name: Expr[String])(using Quotes): Expr[String] =
    val prefix = Base.boxed(Base.shout("dear ")).value
    '{ ${ Expr(prefix) } + $name }
