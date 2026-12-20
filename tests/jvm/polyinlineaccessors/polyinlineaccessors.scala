package p:
  trait Show[A]:
    def show(a: A): String
  object Show:
    given Show[Int] = a => s"int $a"
    given Show[String] = a => s"string $a"

  class Box(n: Int):
    private[p] def pair[A](a: A): (Int, A) = (n, a)
    private[p] def empty[A]: List[A] = Nil
    private[p] def shown[A](a: A)(using s: Show[A]): String = s.show(a) + n
    private[p] def bounded[A <: Comparable[A], B >: A](a: A, b: B)(f: (A, B) => Int): Int = f(a, b) + n
    private[p] def many[A](as: A*): Seq[A] = as
    private[p] def later[A](a: => A): () => A = () => a
    private[p] def wrap[F[_], A](fa: F[A])(g: F[A] => A): A = g(fa)
    private[p] def plain(using s: Show[Int]): String = s.show(n)
    private[p] def old(a: Int)(implicit s: Show[Int]): String = s.show(a + n)
    private[p] def both(a: Any): String = "any"
    private[p] def both[A](a: List[A]): String = "list"
    private[p] def named[A](first: A, second: A): (A, A) = (first, second)

  class Cell[A](val value: A):
    private[p] def next[U](y: U): (A, U) = (value, y)
    private[p] def same[A](y: A): (Cell.this.value.type, A) = (value, y)
    private[p] def shown(using s: Show[A]): String = s.show(value)

  object Box:
    inline def show(inline b: Box): String = b.pair("x").toString
    inline def empty(b: Box): List[Int] = b.empty[Int]
    inline def shown[T](b: Box, t: T)(using Show[T]): String = b.shown(t)
    inline def bounded(b: Box): Int = b.bounded("a", "b")((x, y) => x.compareTo(y.toString))
    inline def many(b: Box): Seq[Int] = b.many(1, 2, 3)
    inline def spread(b: Box, xs: Seq[Int]): Seq[Int] = b.many(xs*)
    inline def later(b: Box): () => String = b.later { println("evaluated"); "later" }
    inline def wrap(b: Box): Int = b.wrap(List(4, 5))(_.sum)
    inline def plain(b: Box): String = b.plain
    inline def old(b: Box): String = b.old(1)
    inline def both(b: Box): String = b.both(List(1)) + b.both(1)
    inline def named(b: Box): (Int, Int) = b.named(second = 1, first = 2)
    inline def function(b: Box): Int => (Int, Int) = b.pair[Int]

  object Cell:
    inline def next[A](x: A): (A, Int) = { val c = new Cell[A](x); c.next(1) }
    inline def same[A](c: Cell[A]): (Any, Int) = c.same(2)
    inline def shown[A](c: Cell[A])(using Show[A]): String = c.shown

import p.*

@main def polyinlineaccessors(): Unit =
  val b = new Box(1)
  println(Box.show(b))
  println(Box.empty(b))
  println(Box.shown(b, "s"))
  println(Box.shown(b, 2))
  println(Box.bounded(b))
  println(Box.many(b))
  println(Box.spread(b, List(4)))
  println(Box.later(b)())
  println(Box.wrap(b))
  println(Box.plain(b))
  println(Box.old(b))
  println(Box.both(b))
  println(Box.named(b))
  println(Box.function(b)(7))
  println(Cell.next("n"))
  println(Cell.same(new Cell("c")))
  println(Cell.shown(new Cell(3)))
  for m <- (Box.getClass.getDeclaredMethods ++ Cell.getClass.getDeclaredMethods).filter(_.getName.startsWith("inline$")).map(_.toGenericString.replace("program_polyinlineaccessors.", "")).sorted do println(m)
