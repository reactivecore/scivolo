// A lambda in an anonymous class that a local def of a value class method creates (#1330).
trait Timed {
  def uncons: Option[Option[(Int, Timed)]]
  def timeout: Int
}

object Outer {
  final class Ops(private val self: List[Int]) extends AnyVal {
    def timed(implicit F: Ordering[Int]): Option[Int] =
      Some((1, "abc")).flatMap { case (initial, time) =>
        def toTimed(s: List[Int]): Timed =
          new Timed {
            def uncons: Option[Option[(Int, Timed)]] =
              Some(s.headOption.map(h => (h, s.drop(1)))).map(_.map { case (r, next) => r -> toTimed(next) })
            def timeout: Int = time.length + F.compare(initial, 0)
          }
        toTimed(self).uncons.flatten.map(_._2.timeout)
      }
  }
}

@main def valueclasslambdaowner(): Unit =
  println(new Outer.Ops(List(1, 2)).timed)
