import scala.quoted.*

object H:
  inline def shown[T: Type](using Quotes): String = Type.show[List[T]]
  inline def one[T: Type](using Quotes): String = Type.show[T]
  inline def ex[T: Type](x: Expr[T])(using Quotes): Expr[List[T]] = '{ val l: List[T] = List[T]($x); l }
  inline def exs[T](x: Expr[T])(using Type[T], Quotes): String = '{ List[T]($x) }.show
  inline def two[A: Type, B: Type](using Quotes): String = Type.show[Map[A, List[B]]]
  inline def mat[T: Type](using Quotes): String = Type.of[Option[T]] match { case '[Option[Int]] => "int"; case '[Option[t]] => Type.show[t] }
object M:
  type Al = String
  def pI[U: Type](u: Expr[U])(using Quotes): Expr[String] =
    val s = List(H.shown[Int], H.shown[U], H.shown[List[U]], H.shown[Al], H.one[Int], H.one[U], H.one[Al], H.exs('{ 1 }), H.exs[U](u), H.two[U, Int], H.two[Int, U], H.two[U, U], H.mat[Int], H.mat[U], H.ex(u).show).mkString("; ")
    '{ ${ Expr(s) } + ${ H.ex[U](u) } + ${ H.ex[Int]('{ 3 }) } }
  inline def p[U](u: U): String = ${ pI[U]('u) }
