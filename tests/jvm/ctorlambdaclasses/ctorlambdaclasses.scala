abstract class Getter { def get: Int }
abstract class Runner { val run: Int => Int }

abstract class Ev[A] {
  def value: A
  def flatMap[B](f: A => Ev[B]): Ev[B] =
    this match {
      case c: FlatMapped[A] @unchecked =>
        new FlatMapped[B] {
          type Start = c.Start
          val start: () => Ev[Start] = c.start
          val run: Start => Ev[B] = (s: c.Start) =>
            new FlatMapped[B] {
              type Start = A
              val start = () => c.run(s)
              val run: Start => Ev[B] = f
            }
        }
      case _ =>
        new FlatMapped[B] {
          type Start = A
          val start = () => Ev.this
          val run: Start => Ev[B] = f
        }
    }
}
final class Now[A](val value: A) extends Ev[A]
abstract class FlatMapped[A] extends Ev[A] {
  type Start
  val start: () => Ev[Start]
  val run: Start => Ev[A]
  def value: A = run(start().value).value
}

object Test {
  def runner(c: Int): Runner =
    new Runner {
      val run: Int => Int = (s: Int) =>
        new Getter {
          def get = c + s
        }.get
    }

  def main(args: Array[String]): Unit = {
    println(runner(1).run(2))
    println(new Now(1).flatMap(x => new Now(x + 1)).flatMap(x => new Now(x * 10)).value)
  }
}
