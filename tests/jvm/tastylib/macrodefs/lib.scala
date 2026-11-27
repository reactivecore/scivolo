import scala.quoted.*

object Impl:
  def shoutImpl(s: Expr[String])(using Quotes): Expr[String] = Expr(s.valueOrAbort.toUpperCase)
  def bangImpl(s: Expr[String])(using Quotes): Expr[String] = '{ $s + "!" }

object Mac:
  inline def shout(inline s: String): String = ${ Impl.shoutImpl('s) }
  inline def bang(inline s: String): String = ${ Impl.bangImpl('{ s.trim }) }

object Quoting:
  inline def one(using Quotes): Expr[Int] = '{ 1 }
