import scala.quoted.*

case class EmptyPackageBox(v: Int)

object EmptyPackageMacros:
  inline def boxed(inline x: Int): EmptyPackageBox = ${ boxedImpl('x) }
  def boxedImpl(x: Expr[Int])(using Quotes): Expr[EmptyPackageBox] = '{ EmptyPackageBox($x) }
