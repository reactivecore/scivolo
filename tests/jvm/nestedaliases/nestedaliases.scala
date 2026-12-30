// Nested generic calls on values whose type is an alias of a type lambda or of an application.

type State = [X] =>> Int => (Int, X)
type Doubled[X] = Int => (X, X)

trait Named[F[_]] { def name: String }
object Named {
  given Named[State] with { def name = "state" }
  given Named[List] with { def name = "list" }
}

def same[F[_], A](fa: F[A]): F[A] = fa
def named[F[_], A](fa: F[A])(using n: Named[F]): F[A] = { println(n.name); fa }
def last[F[_], A](a: F[A], b: F[A]): F[A] = b
def first[F[_], A](fs: List[F[A]]): F[A] = fs.head

def state: State[Int] = s => (s, 1)
def doubled: Doubled[Int] = s => (s, s + 1)

def chosen(x: State[Int]): String = "state"
def chosen(x: Any): String = "any"

@main def nestedaliases(): Unit = {
  println(same(same(state))(2))
  println(same(same(same(doubled)))(2))
  println(named(named(state))(3))
  println(named(named(List(1))))
  println(chosen(same(same(state))))
  println(same(first(List(same(state))))(5))
  println(last(same(state), same(doubled))(9))
}
