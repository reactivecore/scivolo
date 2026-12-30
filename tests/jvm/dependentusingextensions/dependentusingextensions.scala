import scala.language.implicitConversions

trait Show[T]:
  def s: String
given Show[Int] = new Show[Int] { def s = "Int" }
given Show[String] = new Show[String] { def s = "String" }
trait Elem[C, E]
given [A] => Elem[List[A], A] = new Elem[List[A], A] {}
trait Of[C]:
  type A
given [X] => (Of[Option[X]] { type A = X }) = new Of[Option[X]] { type A = X }

class Fallback:
  def elem(i: Int): String = "conversion"

class Box[X](val x: X)
object Box:
  given [X] => Conversion[Box[X], Fallback] = _ => Fallback()
  // The first given decides the type parameters of the later ones.
  extension [X](b: Box[X])
    def elem[E](using e: Elem[X, E], n: Show[E])(i: Int): String = "extension " + n.s
    def pairs[K, V](using e: X <:< (K, V), k: Show[K], v: Show[V]): String = k.s + v.s
    def member(using o: Of[X], n: Show[o.A]): String = n.s

@main def dependentusingextensions(): Unit =
  println(Box(List(1)).elem(1))
  val s: String = Box(List("a")).elem(1)
  println(s)
  println(Box((1, "a")).pairs)
  println(Box(Option(1)).member)
