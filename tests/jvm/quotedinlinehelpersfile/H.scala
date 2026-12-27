import scala.quoted.*

object H:
  inline def shown[T: Type](using Quotes): String = Type.show[List[T]]
  inline def one[T: Type](using Quotes): String = Type.show[T]
  inline def ex[T: Type](x: Expr[T])(using Quotes): Expr[List[T]] = '{ val l: List[T] = List[T]($x); l }
  inline def exs[T](x: Expr[T])(using Type[T], Quotes): String = '{ List[T]($x) }.show
  inline def two[A: Type, B: Type](using Quotes): String = Type.show[Map[A, List[B]]]
  inline def mat[T: Type](using Quotes): String = Type.of[Option[T]] match { case '[Option[Int]] => "int"; case '[Option[t]] => Type.show[t] }
