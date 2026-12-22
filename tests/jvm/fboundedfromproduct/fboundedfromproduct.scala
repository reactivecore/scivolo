import scala.deriving.Mirror

case class FbV(i: Int) extends Ordered[FbV] {
  def compare(that: FbV): Int = i - that.i
}

case class FbNode[T <: Ordered[T]](value: T)
case class FbPair[A, T <: Comparable[T]](a: A, t: T)

object fboundedfromproduct {
  def main(args: Array[String]): Unit = {
    println(summon[Mirror.ProductOf[FbNode[FbV]]].fromProduct(Tuple1(FbV(1))))
    println(summon[Mirror.ProductOf[FbPair[Int, String]]].fromProduct((1, "s")))
  }
}
