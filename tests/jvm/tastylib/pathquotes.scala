import scala.quoted.*

trait Box[A] { type Elem; type T <: A; type U <: Elem }

def path(b: Box[Int])(x: Expr[b.T])(using Quotes, Type[b.T]): Expr[Any] = '{ val y: Any = $x; y }
def elem(b: Box[Int] { type Elem = String })(x: Expr[b.U])(using Quotes, Type[b.U]): Expr[Any] =
  '{ val y: Any = $x; y }
