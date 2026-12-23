import scala.quoted.*

object Macros {
  def listImpl[T: Type](using Quotes): Expr[String] = Expr(Lib.listOf[T])
  def mapImpl[T: Type](using Quotes): Expr[String] = Expr(Lib.mapOf[T])
  def emptyImpl[T: Type](using Quotes): Expr[String] = {
    val e = Lib.emptyOf[T]
    '{ $e.toString + " " + ${ Expr(e.show) } }
  }
  def explicitImpl[T: Type](using Quotes): Expr[String] = {
    val other: Type[T] = Type.of[Int].asInstanceOf[Type[T]]
    Expr(Lib.listOf[T](using other, summon[Quotes]))
  }
  def patternImpl(t: Type[?])(using Quotes): Expr[String] = t match {
    case '[u] => Expr(Lib.listOf[u])
  }
  def nestedImpl[T: Type](using Quotes): Expr[String] = Expr(Lib.optionOfListOf[T])
  def constsImpl(using Quotes): Expr[String] = {
    val shown = List(Type.show[1.5f], Type.show[0.1f], Type.show[3.4028235e38f], Type.show[2.0],
      Type.show[1e10], Type.show[1.0e-5], Type.show[-0.0], Type.show[4.9e-324], Type.show[1.4e-45f])
    Expr(shown.mkString(" "))
  }
  def healedImpl[T: Type](using Quotes): Expr[String] = {
    val e = Lib.healedEmptyOf[T]
    '{ $e.toString + " " + ${ Expr(Lib.healedListOf[T] + " " + e.show) } }
  }
  def givenImpl[T](t: Type[T])(using Quotes): Expr[String] = {
    given Type[T] = t
    Expr(Lib.healedListOf[T])
  }
  def localImpl[T: Type](using Quotes): Expr[String] =
    Expr(Lib.localDef[T] + " " + Lib.localGiven[T] + " " + Lib.localClass[T])
  inline def local[T]: String = ${ localImpl[T] }
  inline def healed[T]: String = ${ healedImpl[T] }
  inline def viaGiven[T]: String = ${ givenImpl(Type.of[T]) }
  inline def list[T]: String = ${ listImpl[T] }
  inline def consts: String = ${ constsImpl }
  inline def map[T]: String = ${ mapImpl[T] }
  inline def empty[T]: String = ${ emptyImpl[T] }
  inline def explicit[T]: String = ${ explicitImpl[T] }
  inline def pattern[T]: String = ${ patternImpl(Type.of[T]) }
  inline def nested[T]: String = ${ nestedImpl[T] }
}
