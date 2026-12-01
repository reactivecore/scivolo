import java.util.UUID

final class Wrapper[T](left: T) {
  def shouldBe[R](right: R)(implicit caneq: CanEqual[T, R]): Unit = println(left == right)
}

object canequalgivens {
  extension [T, R](left: T) infix def same(right: R)(implicit eq: CanEqual[T, R]): Boolean = left == right

  def sameAs[A, B](a: A, b: B)(using CanEqual[A, B]): Boolean = a == b

  def owner: Option[Option[UUID]] = Some(None)

  def pairs: Seq[(String, Option[String])] = Seq(("a", Some("b")))

  def main(args: Array[String]): Unit = {
    println(Option((1, "a")) same Some(1 -> "a"))
    println(Option(1) same None)
    println(List(1) same Nil)
    println(owner same Some(None))
    val listeners: Option[Seq[String]] = Some(Seq("e:5:click"))
    Wrapper(listeners).shouldBe(Some(Seq("e:5:click")))
    val after: Option[List[String]] = Some(Nil)
    Wrapper(after).shouldBe(Some(Nil))
    println(sameAs(pairs, Seq(("a", Some("b")))))
    Wrapper(Vector(1)).shouldBe(Vector.empty)
    Wrapper(List(1)).shouldBe(List.empty)
    Wrapper(run(Left(10))).shouldBe(Left(10))
  }

  def run[E, T](f: => Either[E, T]): Either[E, T] = f
}
