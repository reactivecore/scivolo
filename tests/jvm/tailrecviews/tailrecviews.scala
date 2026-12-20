import scala.annotation.tailrec

object Fast {
  trait Module {
    type List[+A]
    def of[A](as: A*): List[A]
    def isEmpty[A](as: List[A]): Boolean
    def head[A](as: List[A]): A
    def tail[A](as: List[A]): List[A]
  }
  final val module: Module = new Module {
    type List[+A] = scala.List[A]
    def of[A](as: A*): List[A] = as.toList
    def isEmpty[A](as: List[A]) = as.isEmpty
    def head[A](as: List[A]) = as.head
    def tail[A](as: List[A]) = as.tail
  }
  type List[+A] = module.List[A]

  implicit final class Ops[A](private val self: List[A]) extends AnyVal {
    @tailrec
    def foldLeft[Z](z: Z)(f: (Z, A) => Z): Z =
      if (module.isEmpty(self)) z
      else tail.foldLeft(f(z, module.head(self)))(f)
    def tail: List[A] = module.tail(self)
  }
}

@main def Test(): Unit = {
  println(new Fast.Ops(Fast.module.of(1, 2, 3)).foldLeft(0)(_ + _))
  println(new Fast.Ops(Fast.module.of(List.range(0, 100000)*)).foldLeft(0)((n, _) => n + 1))
  val cells = new Cell(1, new Cell(2, new Cell(3, null)))
  println(cells.last)
  println(cells.drop(2).head)
  println(cells.count)
  println(cells.lastAs[Any])
  println(new Meters(40).halve(3).n)
}

final class Cell[A](val head: A, val tail: Cell[A])

implicit class Cells[A](val self: Cell[A]) extends AnyVal {
  @tailrec
  def last: A = if self.tail == null then self.head else new Cells(self.tail).last

  @tailrec
  def drop(n: Int): Cell[A] = if n == 0 then self else self.tail.drop(n - 1)

  @tailrec
  def lastAs[B >: A]: B = if self.tail == null then self.head else self.tail.lastAs[B]

  def count: Int = if self == null then 0 else 1 + self.tail.count
}

class Meters(val n: Int) extends AnyVal {
  @tailrec
  final def halve(steps: Int): Meters = if steps == 0 then this else new Meters(n / 2).halve(steps - 1)
}
