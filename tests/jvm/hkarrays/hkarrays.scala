trait Sized:
  def size[F[_]](x: Array[F[Int]]): Int
  def bounded[F[X] <: List[X]](x: Array[F[Int]]): Int

class SizedImpl extends Sized:
  def size[F[_]](x: Array[F[Int]]): Int = x.length
  def bounded[F[X] <: List[X]](x: Array[F[Int]]): Int = x.length + x(0).length

trait Base[G[_]]:
  def put(x: Array[G[Int]]): Int

class Concrete extends Base[List]:
  def put(x: Array[List[Int]]): Int = x.length

object Test:
  def lambda[F[_]](x: Array[([X] =>> F[X])[Int]]): Int = x.length
  def nested[F[_]](x: Array[Array[F[Int]]]): Int = x.length + x(0).length

  def main(args: Array[String]): Unit =
    val s: Sized = SizedImpl()
    println(s.size[Option](Array(Some(1), None)))
    println(s.bounded[List](Array(List(1, 2))))
    println((Concrete(): Base[List]).put(Array(Nil, Nil, Nil)))
    println(lambda[List](Array(Nil)))
    println(nested[Option](Array(Array[Option[Int]](None))))
