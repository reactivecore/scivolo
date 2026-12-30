package polylib

trait Show[A] { def show(a: A): String }
object Show {
  given int: Show[Int] = i => "i" + i
  given string: Show[String] = s => "s" + s
}

type Shown = [A] => Show[A] ?=> A => String

trait Base {
  def shown: Shown
  def sized: [A] => (List[A], Int) ?=> Int = [A] => (l: List[A], i: Int) ?=> l.size + i
  def result[A](f: [B] => (b: B) ?=> (A, B), a: A): (A, Int) = f[Int](using 4)
}

object Lib {
  val dependent: [A] => (l: List[A]) ?=> l.type = [A] => (l: List[A]) ?=> l
  val bounded: [A: Show] => List[A] ?=> String = [A: Show] => (l: List[A]) ?=> l.map(summon[Show[A]].show).mkString
  def apply(f: Shown): String = f[Int](1) + f[String]("a")
  inline def inlined(f: [A] => A ?=> List[A]): List[Any] = f[Int](using 1) ++ f[String](using "b")
  def base: Base = new Base { def shown = [A] => (s: Show[A]) ?=> (a: A) => s.show(a) + "!" }
}
