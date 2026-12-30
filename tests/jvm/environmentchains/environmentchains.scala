// Chains of generic calls that keep the environment and result types open until a member is selected.

trait Name[T] { def text: String }
def name[T](s: String): Name[T] = new Name[T] { def text = s }
object Name {
  given any: Name[Any] = name("Any")
  given base: Name[Base] = name("Base")
  given derived: Name[Derived] = name("Derived")
}
class Base
class Derived extends Base

class Task[-R, +A] {
  def flatMap[R1 <: R, B](f: A => Task[R1, B]): Task[R1, B] = new Task
  def map[B](f: A => B): Task[R, B] = new Task
  def or[R1 <: R, A1 >: A](other: Task[R1, A1]): Task[R1, A1] = new Task
  def provide[R1 <: R](f: Task[R1, R1]): Task[R1, A] = new Task
}
def never: Task[Any, Nothing] = new Task
def environment[R]: Task[R, R] = new Task
def access[R, A](f: R => A): Task[R, A] = new Task
def same[R, A](t: Task[R, A]): Task[R, A] = t
def raised[R, A >: R](t: Task[R, A]): Task[R, A] = t

def result[A](t: Task[?, A])(using n: Name[A]): String = n.text

@main def environmentchains(): Unit = {
  // A variable that only another variable bounds is instantiated from below.
  val once = environment[Derived].flatMap(x => environment).map(x => x)
  println(result(once))
  val nested = environment[Derived].flatMap(x => never.flatMap(y => environment)).map(x => x)
  println(result(nested))

  // The declared upper bound of `provide` bounds the variable of `flatMap` as a type.
  val provided = environment[Derived].flatMap(x => environment.provide(environment)).map(x => x)
  println(result(provided))

  // The declared lower bound of `or` bounds the variables of `same` and `raised` as a type.
  println(result(raised(same(environment.or(access((x: Derived) => x))))))
  println(result(raised(same(environment.or(access((x: Derived) => x)))).provide(environment)))
}
