package macrolib

import scala.quoted.*

/** A transparent inline given whose macro aborts for a type that is no union. */
sealed trait IsUnion[A]

object IsUnion:
  transparent inline given derived[A]: IsUnion[A] = ${ impl[A] }

  def impl[A: Type](using Quotes): Expr[IsUnion[A]] =
    import quotes.reflect.*
    TypeRepr.of[A].dealias match
      case _: OrType => '{ new IsUnion[A] {} }
      case _ => report.errorAndAbort("not a union")

trait Described[A]:
  def show: String

trait LowDescribed:
  given fallback[A]: Described[A] = new Described[A] { def show = "fallback" }

object Described extends LowDescribed:
  inline given union[A](using IsUnion[A]): Described[A] = new Described[A] { def show = "union" }

/** A non-transparent inline given whose macro aborts for a type that is no union. */
sealed trait UnionCodec[A]

object UnionCodec:
  inline given derived[A]: UnionCodec[A] = ${ impl[A] }

  def impl[A: Type](using Quotes): Expr[UnionCodec[A]] =
    import quotes.reflect.*
    TypeRepr.of[A].dealias match
      case _: OrType => '{ new UnionCodec[A] {} }
      case _ => report.errorAndAbort("not a union")

  /** Whether `Expr.summon` finds a `UnionCodec[A]`. */
  inline def found[A]: Boolean = ${ foundImpl[A] }

  def foundImpl[A: Type](using Quotes): Expr[Boolean] =
    Expr(Expr.summon[UnionCodec[A]].isDefined)
