import scala.deriving.Mirror

trait Kind[Up <: AnyKind]:
  infix type of[M <: Mirror, O <: Up] = M { type MirroredType = O }
  type At[M <: Mirror, O <: Up] = M of O

object K0 extends Kind[Any]

case class P(x: Int)

@main def Test(): Unit =
  val m: K0.At[Mirror.Product, P] = summon[Mirror.ProductOf[P]]
  println(m.fromProduct(Tuple1(3)))
