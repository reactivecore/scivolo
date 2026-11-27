package th
import scala.quoted.*
object Impl:
  def lenImpl(s: Expr[String])(using Quotes): Expr[Any] = Expr(s.valueOrAbort.length)
