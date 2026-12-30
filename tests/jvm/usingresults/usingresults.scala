trait Functor[F[_]] { def map[A, B](fa: F[A])(f: A => B): F[B] }
object Functor {
  given Functor[usingresults.State] with {
    def map[A, B](fa: Int => (Int, A))(f: A => B) = s => { val (t, a) = fa(s); (t, f(a)) }
  }
  given Functor[List] with { def map[A, B](fa: List[A])(f: A => B) = fa.map(f) }
}

object usingresults {
  type State = [X] =>> Int => (Int, X)

  def id[F[_], A](fa: F[A])(using Functor[F]): F[A] = fa
  def same[A](a: A)(using Ordering[Int]): A = a
  implicit class Mapped[F[_], A](val fa: F[A]) {
    def mapped[B](f: A => B)(using m: Functor[F]): F[B] = m.map(fa)(f)
  }
  def state: State[Int] = s => (s, 1)

  def main(args: Array[String]): Unit = {
    println(id(state)(1))
    println(id(List(1, 2))(1))
    println(List(1, 2).mapped(_ + 1)(0))
    println(state.mapped(_.toString + "a")(3)._2.length)
    println(same((x: Int) => x + 1)(2))
    println(same(List("a"))(0).length)
  }
}
