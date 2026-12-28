import scala.reflect.ClassTag

trait Monad[F[_]] {
  def name: String
  def fail[T](t: String): F[T]
}
given Monad[List] { def name = "List"; def fail[T](t: String) = Nil }
given Monad[Option] { def name = "Option"; def fail[T](t: String) = None }

implicit class Handle[F[_], A](r: F[A]) {
  def handle(f: PartialFunction[String, F[A]])(using m: Monad[F]): (String, F[A]) = (m.name, f("a"))
}
implicit class HandleBounded[F[_] <: Option[?], A](r: F[A]) {
  def handleBounded(f: PartialFunction[String, F[A]])(using m: Monad[F]): (String, F[A]) = (m.name, f("a"))
}

class OfOne[F[_]](using m: Monad[F]) {
  def go[T](r: F[T]) = r.handle { e => m.fail(e) }
}
class OfBounded[F[_] <: Option[?]](using m: Monad[F]) {
  def go[T](r: F[T]) = r.handleBounded { e => m.fail(e) }
}

trait Bi[F[_, _]] {
  def name: String
  def fail[E, T](e: E): F[E, T]
}
given Bi[Either] { def name = "Either"; def fail[E, T](e: E) = Left(e) }

implicit class HandleTwo[F[_, _], E, A](r: F[E, A]) {
  def handleTwo(f: PartialFunction[E, F[E, A]])(using m: Bi[F]): (String, F[E, A]) = (m.name, r)
}

class OfTwo[F[_, _]](using m: Bi[F]) {
  def go[E, T](r: F[E, T]) = r.handleTwo { e => m.fail(e) }
}

type Top = Any
def tagged[A <: Top](f: PartialFunction[String, A])(using t: ClassTag[A]): String = t.toString
def taggedList[A <: List[Int]](f: PartialFunction[String, A])(using t: ClassTag[A]): String = t.toString

trait Show[-A] { def name: String }
given Show[Top] { def name = "Top" }
def shown[A <: Top](f: PartialFunction[String, A])(using s: Show[A]): String = s.name

@main def partialhandlers(): Unit = {
  println(OfOne[List].go(List(1)))
  println(OfBounded[Option].go(Some(1)))
  println(OfTwo[Either].go(Right(1)))
  println(tagged { s => s.length })
  println(taggedList { s => List(s.length) })
  println(shown { s => s.length })
}
