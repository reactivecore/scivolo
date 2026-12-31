/** A sink of a stream, with a leftover type that must conform to the input type. */
class Sink[-R, +E, -In, +L, +Z](val z: Z) {
  def *>[R1 <: R, E1 >: E, A0, In1 <: In, L1 >: L <: In1, Z1](that: => Sink[R1, E1, In1, L1, Z1])(implicit ev: L <:< In1): Sink[R1, E1, In1, L1, Z1] = that
}

object Sink {
  def dropWhile[In](p: In => Boolean): Sink[Any, Nothing, In, In, Any] = new Sink(())
  def head[In]: Sink[Any, Nothing, In, In, Option[In]] = new Sink(None)
  def dropUntil[In](p: In => Boolean): Sink[Any, Nothing, In, In, Any] =
    Sink.dropWhile((x: In) => !p(x)) *> Sink.head
}

/** Bounds passed on along a cycle of type variables. */
object sinkbounds {
  def main(args: Array[String]): Unit = println(Sink.dropUntil[Int](_ > 1).z)
}
