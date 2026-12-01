package macrolib

import scala.quoted.*

/** The owners of the members a method `run` overrides, by `Symbol.allOverriddenSymbols`. */
object Overridden:
  inline def owners[T]: String = ${ ownersImpl[T] }

  def ownersImpl[T: Type](using Quotes): Expr[String] =
    import quotes.reflect.*
    val run = TypeRepr.of[T].typeSymbol.declaredMethod("run").head
    Expr(run.allOverriddenSymbols.map(_.owner.name).mkString(","))

trait RunA:
  def run: Int

trait RunB extends RunA:
  def run: Int = 1

class RunC extends RunB:
  override def run: Int = 2
