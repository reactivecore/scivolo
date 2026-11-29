// `summonFrom` patterns binding types: the outer one binds `t` to the found evidence's argument,
// the inner one searches with it.
import scala.compiletime.summonFrom

case class A[T]()
case class B[T]()

object Test {
  given A[Int] = A[Int]()
  given B[Int] = B[Int]()
  given B[String] = B[String]()

  transparent inline def locateB: B[?] =
    summonFrom {
      case _: A[t] =>
        summonFrom {
          case b: B[`t`] => b
        }
    }

  val b = locateB
}
