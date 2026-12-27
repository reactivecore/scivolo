import scala.quoted.*
object M:
  type Al = String
  def pI[U: Type](u: Expr[U])(using Quotes): Expr[String] =
    val s = List(H.shown[Int], H.shown[U], H.shown[List[U]], H.shown[Al], H.one[Int], H.one[U], H.one[Al], H.exs('{ 1 }), H.exs[U](u), H.two[U, Int], H.two[Int, U], H.two[U, U], H.mat[Int], H.mat[U], H.ex(u).show).mkString("; ")
    '{ ${ Expr(s) } + ${ H.ex[U](u) } + ${ H.ex[Int]('{ 3 }) } }
  inline def p[U](u: U): String = ${ pI[U]('u) }
