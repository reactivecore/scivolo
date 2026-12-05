import scala.quoted.*

object Bounds:
  inline def show: String = ${ showImpl }

  def showImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val t = TypeBoundsTree(TypeTree.of[Nothing], TypeTree.of[Any])
    val int = TypeTree.of[Int]
    val alias = TypeBoundsTree(int, int)
    val TypeBoundsTree(lo, hi) = t: @unchecked
    Expr(List(t.tpe.show, alias.tpe.show, lo.tpe.show, hi.tpe.show).mkString("; "))
