// Deeply nested calls whose type parameters bound each other, compiled in time linear in their depth.

extension [A](a: A) def max2[B >: A](b: B)(using o: Ordering[B]): B = o.max(a, b)

class Tag[A]
object Tag { given tag[A]: Tag[A] = Tag() }
class Cell[A] { def over[B >: A](other: Cell[B])(using Tag[B]): Cell[B] = other }
def cell[X]: Cell[X] = Cell()

// The result of a type constructor variable applied to another one gives the given of its element.
class Shown[T](val text: String)
trait LowShown { given Shown[Int] = Shown("Int") }
object Shown extends LowShown {
  given Shown[Any] = Shown("Any")
  given list[T](using t: Shown[T]): Shown[List[T]] = Shown("List " + t.text)
}
def shown[A](a: A)(using s: Shown[A]): String = s.text
trait Effect[F[_]]
given Effect[List]()
def lifted[F[_], A, B](a: A)(f: A => F[B])(using Effect[F]): F[B] = f(a)

@main def nestedboundedcalls(): Unit = {
  println(0.max2(1.max2(2.max2(3.max2(4.max2(5.max2(6.max2(7.max2(8.max2(9.max2(10.max2(11.max2(2)))))))))))))
  val cells: Cell[Int] =
    cell.over(cell.over(cell.over(cell.over(cell.over(cell.over(cell.over(cell.over(cell.over(cell.over(cell))))))))))
  println(cells != null)
  println(shown(lifted(1)(x => List(x + 1))))
}
