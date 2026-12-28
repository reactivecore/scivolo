trait Trace
object Trace { given Trace = new Trace {} }

final class Sample[-R, +A](val value: A)

object Sample {
  def shrinkIntegral[A](smallest: A)(a: A)(implicit I: Integral[A], trace: Trace): Sample[Any, A] =
    new Sample(I.plus(a, smallest))
  def plain[A](smallest: A)(a: A): Sample[Any, A] = new Sample(a)
  def curried[A](x: A)(y: A)(z: A)(using I: Integral[A]): Sample[Any, A] = new Sample(I.plus(x, I.plus(y, z)))
  def evidence[A](x: A)(y: A)(using I: Integral[A]): Sample[Any, I.type] = new Sample(I)
}

@main def etaresultimplicits(): Unit = {
  val bytes = List(1, 2).map(_.toByte)
  val shrunk: List[Sample[Any, Byte]] = bytes.map(Sample.shrinkIntegral(0))
  println(shrunk.map(_.value))
  val plain: List[Sample[Any, Byte]] = bytes.map(Sample.plain(0))
  println(plain.map(_.value))
  val curried: List[Byte => Sample[Any, Byte]] = bytes.map(Sample.curried(1))
  println(curried.map(_(5).value))
  val evidence: List[Sample[Any, Integral[Long]]] = List(1L).map(Sample.evidence(0))
  println(evidence.map(_.value.plus(3L, 4L)))
}
