import scala.reflect.ClassTag

object Test:
  def make[F[_]](n: Int)(using ClassTag[F[Int]]): Array[F[Int]] = new Array[F[Int]](n)
  def bounded[F[X] <: List[X]](n: Int): Array[F[Int]] = new Array[F[Int]](n)
  def nested[F[_]](n: Int)(using ClassTag[Array[F[Int]]]): Array[Array[F[Int]]] =
    new Array[Array[F[Int]]](n)

  def filled[F[_]](x: F[Int])(using ClassTag[F[Int]]): F[Int] =
    val a = new Array[F[Int]](3)
    a(1) = x
    a(1)

  inline def inlined[F[_]](n: Int): Array[F[Int]] = new Array[F[Int]](n)

  def lists(a: Array[List[Int]]): Int = a.length
  def options(a: Array[Array[Option[Int]]]): Int = a.length + a(0).length

  def main(args: Array[String]): Unit =
    println(make[List](2).length)
    println(lists(make[List](3)))
    println(lists(bounded[List](4)))
    val n = nested[Option](5)
    n(0) = Array(Some(1), None)
    println(options(n))
    println(filled[Option](Some(7)))
    println(lists(inlined[List](6)))
    println(inlined[Option](1).asInstanceOf[AnyRef].isInstanceOf[Array[Option[Int]]])
