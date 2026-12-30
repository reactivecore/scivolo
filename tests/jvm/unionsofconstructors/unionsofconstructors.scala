case class Cat(i: Int)
case class Dog(i: Int)

trait Shown[A] { def text: String }
trait LowShown { given other: [A] => Shown[A] = new Shown[A] { def text = "other" } }
object Shown extends LowShown:
  given Shown[Int | Cat | Dog] = new { def text = "members" }
  given Shown[Option[Nothing]] = new { def text = "option" }

def shown[A](x: List[A])(using s: Shown[A]): String = s.text

def widened[F[+_], A, B >: A](x: F[A], y: B): F[B] = x
def widened3[F[+_], A, B >: A, C >: B](x: F[A], y: B, z: C): F[C] = x
def mapped[F[+_], A, B >: A](x: F[A], y: F[A] => B): List[B] = List(y(x))
def invariant[F[_], A, B >: A](x: F[A], y: B): (F[A], B) = (x, y)

@main def unionsofconstructors(): Unit =
  val c = "x".nonEmpty
  val r = widened(List(1), if c then Cat(1) else Dog(1))
  println(shown(r))
  val s: List[Int | Cat | Dog] = r
  println(s)
  val t = widened(Nil, if c then 1 else "b")
  val u: List[Int | String] = t
  println(u)
  val v = widened3(Nil, None, Cat(2))
  println(v)
  val (w, x) = invariant(List(1), if c then 2 else 3)
  println(w.head + x)
  println(shown(mapped(Some(None), q => None)))
