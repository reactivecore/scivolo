trait HasBar:
  type Bar[A]

object Test:
  def union(b: Boolean): Any =
    class Foo[X]:
      def x: X = ???
    class Bar extends Foo[String]
    class Baz[Y] extends Foo[Y]
    if b then Bar() else Baz[Int]()

  def applied: AnyRef =
    class Box[X](val x: X)
    Box(1)

  def member: HasBar =
    new HasBar:
      type Bar[A] = J[A]
      sealed abstract class J[A]
