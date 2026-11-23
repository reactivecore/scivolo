//> using scala 3.9.0

trait Sized:
  def size[F[_]](x: Array[F[Int]]): Int

class SizedImpl extends Sized:
  def size[F[_]](x: Array[F[Int]]): Int = x.length

class Box[F[_]]:
  def put(x: Array[F[Int]]): Array[F[Int]] = x

object HkArrays:
  def hkArr[F[_]](x: Array[F[Int]]) = x
  def nested[F[_], G[_]](x: Array[F[G[Int]]]) = x
  def bounded[F[X] <: List[X]](x: Array[F[Int]]) = x

@main def hkarrays(): Unit =
  println(HkArrays.hkArr[List](Array(List(1))).length)
  println(HkArrays.nested[List, Option](Array(List(Some(2)))).head)
  println(HkArrays.bounded[List](Array(List(3, 4))).head)
  println(Box[Option]().put(Array(Some(5))).head)
  println((SizedImpl(): Sized).size[Option](Array(Some(6), None)))
