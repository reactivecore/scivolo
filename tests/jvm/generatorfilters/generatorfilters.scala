//> using options -source:3.3
sealed trait Alg[A]
case class One[A](value: Int, f: Int => A) extends Alg[A]
case class Two[A](value: Int) extends Alg[A]

object Generatorfilters {
  def sum[A](a: Option[Alg[A]], b: Option[Alg[A]]): Option[Int] =
    for {
      One(x, _) <- a
      One(y, _) <- b
    } yield x + y

  def main(args: Array[String]): Unit = {
    println(sum[Int](Some(One(1, _ + 1)), Some(One(2, _ + 1))))
    println(sum[Int](Some(One(1, _ + 1)), Some(Two(2))))
    println(for (Some(x) <- List(Some(1), None); y = x + 1) yield y)
    for (1 <- List(1, 2)) println("matched")
  }
}
