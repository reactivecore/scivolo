import scala.quoted.*

object Macros {
  def name[T](x: T): String = x.toString
  def sized[F[_], A](x: F[A]): String = "sized " + x

  inline def show[T](inline x: T): String = ${ showImpl[T]('x) }
  def showImpl[T](x: Expr[T])(using Quotes)(using t: Type[T]): Expr[String] =
    '{ name[t.Underlying]($x) }

  inline def wrapped[F[_], A](inline x: F[A]): String = ${ wrappedImpl[F, A]('x) }
  def wrappedImpl[F[_], A](x: Expr[F[A]])(using Quotes)(using f: Type[F], a: Type[A]): Expr[String] =
    '{ sized[f.Underlying, a.Underlying]($x) }
}
