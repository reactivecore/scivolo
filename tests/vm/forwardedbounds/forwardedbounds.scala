final class Sink[-In, +L](val n: Int) {
  def <*>[In1 <: In, L1 >: L <: In1](that: Sink[In1, L1]): Sink[In1, L1] =
    zip(that)

  def zip[In1 <: In, L1 >: L <: In1](that: Sink[In1, L1]): Sink[In1, L1] =
    new Sink[In1, L1](n + that.n)
}

@main def forwardedbounds(): Unit =
  println((new Sink[Int, Int](1) <*> new Sink[Int, Int](2)).n)
