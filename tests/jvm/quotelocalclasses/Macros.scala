import scala.quoted.*

object M:
  inline def twice[T](inline x: T): List[T] = ${ twiceImpl[T]('x) }

  def twiceImpl[T: Type](x: Expr[T])(using Quotes): Expr[List[T]] =
    '{
      class Holder(val v: T) { def twice: List[T] = List(v, v) }
      new Holder($x).twice
    }
