type E[X] = X match {
  case List[t] => t
  case Option[t] => t
}

sealed abstract class DType
sealed class Int32 extends DType

type ScalaType[U <: DType] <: Int | Float = U match
  case Int32 => Int

abstract class Tensor[T <: DType]:
  def toArray: Array[ScalaType[T]]

object IntTensor extends Tensor[Int32]:
  def toArray: Array[Int] = Array(1, 2, 3)

object Matchresults:
  def elem[A <: List[Int]](a: A): E[A] = a.head.asInstanceOf[E[A]]
  def exact[A >: List[Int] <: List[Int]]: E[A] = 1.asInstanceOf[E[A]]
  def inner[A <: Int](x: E[List[A]]): E[Option[A]] = x
  def arrays[A <: Int](xs: Array[E[List[A]]]): Int = xs.length

  def main(args: Array[String]): Unit =
    println(elem(List(1)))
    println(exact[List[Int]])
    println(inner[Int](3))
    println(arrays[Int](Array(1, 2)))
    val t: Tensor[Int32] = IntTensor
    println(t.toArray.headOption)
    for name <- List("elem", "exact", "inner", "arrays") do
      println(getClass.getMethods.find(_.getName == name).get)