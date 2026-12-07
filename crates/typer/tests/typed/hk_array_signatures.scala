trait Sized:
  def size[F[_]](x: Array[F[Int]]): Int
  def bounded[F[X] <: List[X]](x: Array[F[Int]]): Int
  def ref[F[X] <: AnyRef](x: Array[F[Int]]): Int
  def prim[F[X] <: Int](x: Array[F[String]]): Int
  def nested[F[_]](x: Array[Array[F[Int]]]): Int
  def lambda[F[_]](x: Array[([X] =>> F[X])[Int]]): Int
  def outer[G[X] <: List[X], F[X] <: G[X]](x: Array[F[Int]]): Int
  def plain[F[X] <: List[X]](x: F[Int]): F[String]
  def fbounded[CC[X] <: List[X] & Ordered[CC[X]]](x: Array[CC[Int]]): Int
  def viaArg[F[X] <: X, G[X] <: List[X]](x: Array[F[G[Int]]]): Int

object Use:
  def calls(s: Sized): Int = s.size[Option](Array(Some(1))) + s.bounded[List](Array(Nil))
