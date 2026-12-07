import scala.quoted.*

object InlinedMirrorQuote:
  inline def body(using Quotes): Expr[Int] = '{
    sealed trait S
    object X extends S
    object Y extends S
    summon[scala.deriving.Mirror.SumOf[S]].ordinal(Y)
  }
  def user(using Quotes): Expr[Int] = body
