import scala.quoted.*

trait AnyKindReads[A]
trait AnyKindBox[F <: AnyKind] { def name: String }
trait AnyKindHK[F[_]]

object AnyKindImpl {
  def withOptionsReads[A: Type](using Quotes, Type[AnyKindReads]): Expr[String] =
    Expr(Type.show[AnyKindReads])
}

object anykindclassargs {
  def kinded[F <: AnyKind](using b: AnyKindBox[F]): String = b.name

  given AnyKindBox[List] = new AnyKindBox[List] { def name = "List" }
  given AnyKindBox[Map] = new AnyKindBox[Map] { def name = "Map" }
  given AnyKindBox[AnyKindHK] = new AnyKindBox[AnyKindHK] { def name = "HK" }

  def main(args: Array[String]): Unit =
    println(List(kinded[List], kinded[Map], kinded[AnyKindHK]).mkString(" "))
}
