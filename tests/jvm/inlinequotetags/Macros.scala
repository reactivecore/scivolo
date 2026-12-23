import scala.quoted.*

object Macros {
  def listImpl[T: Type](using Quotes): Expr[String] = Expr(Lib.listOf[T])
  def mapImpl[T: Type](using Quotes): Expr[String] = Expr(Lib.mapOf[T])
  def emptyImpl[T: Type](using Quotes): Expr[String] = {
    val e = Lib.emptyOf[T]
    '{ $e.toString + " " + ${ Expr(e.show) } }
  }
  inline def list[T]: String = ${ listImpl[T] }
  inline def map[T]: String = ${ mapImpl[T] }
  inline def empty[T]: String = ${ emptyImpl[T] }
}
