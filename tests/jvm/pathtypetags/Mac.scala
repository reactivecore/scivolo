import scala.quoted.*

trait Box {
  type A
  given tA: Type[A]
}

case class Tagged[T](e: Expr[T])(using val tpe: Type[T]) { type A = T }

object Macros {
  private def box(using Quotes) = new Box { type A = Char; given tA: Type[A] = Type.of[Char] }

  def directImpl(using Quotes): Expr[String] = {
    val b = box
    import b.given
    Expr(Type.show[List[b.A]])
  }
  inline def direct: String = ${ directImpl }

  def inlinedImpl(using Quotes): Expr[String] = {
    val b = box
    import b.given
    Expr(Lib.listOf[b.A])
  }
  inline def inlined: String = ${ inlinedImpl }

  private def param[T](b: Tagged[T])(using Quotes): String = {
    import b.given
    Type.show[Option[T]]
  }
  def paramsImpl(using Quotes): Expr[List[Any]] = {
    val tagged: List[Tagged[?]] = List(Tagged('{ 1 }), Tagged('{ "a" }))
    val lists = tagged.map { case b: Tagged[t] => import b.tpe; '{ val x: t = ${ b.e }; List[t](x) } }
    val first = tagged.head
    import first.tpe
    val whole = '{ val x: first.A = ${ first.e }; Some[first.A](x) }
    Expr.ofList(whole :: Expr(param(Tagged('{ 'c' }))) :: lists)
  }
  inline def params: List[Any] = ${ paramsImpl }
}
