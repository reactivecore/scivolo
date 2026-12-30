import scala.deriving.Mirror

/** Mirrors of tuple type constructors are of the class those of tuples are of; a case class's is its
  * companion. */
object Mirrors:
  case class K[X](x: X)
  val single = summon[Mirror.Product { type MirroredType[X] = (X, Boolean) }]
  val double = summon[Mirror.Product { type MirroredType[X, Y] = (X, Y, X) }]
  val tuple = summon[Mirror.Of[(Int, Boolean)]]
  val own = summon[Mirror.Product { type MirroredType[X] = K[X] }]

@main def tupleconstructormirrors(): Unit =
  println(Mirrors.single.getClass.getName)
  println(Mirrors.single.fromProduct((1, true)))
  println(Mirrors.double.getClass.getName)
  println(Mirrors.double.fromProduct((1, true, 2)))
  println(Mirrors.tuple.getClass.getName)
  println(Mirrors.own.fromProduct(Tuple1(3)))
