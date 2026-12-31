trait An { def n: String }
class Dog extends An { def n = "dog" }

/** Polymorphic function literals for parameters whose type has type parameters still to infer. */
object polyopenbounds {
  def upper[X](f: [A <: X] => List[A] => X): String = "upper"
  def head[X](l: List[X])(f: [A <: X] => List[A] => X): X = f(l)
  def value[X](f: [A <: X] => A => X): String = "value"
  def lower[X](f: [A >: X] => A => List[X]): String = "lower"
  def two[X, Y](f: [A <: X, B <: Y] => (A, B) => (X, Y)): String = "two"
  def result[X](f: [A] => A => X): X = f("q")
  def found[X](f: [A <: X] => List[A] => X): X = f(Nil)
  def main(args: Array[String]): Unit = {
    println(upper([A <: Int] => (l: List[A]) => l.head))
    println(upper[Int]([A <: Int] => (l: List[A]) => l.head))
    println(upper([A <: String] => (l: List[A]) => { val r: A = l.head; r }))
    println(head(List(1, 2))([A <: Int] => (l: List[A]) => l.last))
    println(value([A <: Int] => (a: A) => a))
    println(lower([A >: Int] => (a: A) => List(1)))
    println(two([A <: Int, B <: String] => (a: A, b: B) => (a, b)))
    println(two([A <: Int, B <: String] => (a, b) => (a, b)))
    println(result([A] => (a: A) => a))
    println(result([A] => (a: A) => List(a)))
    println(result([A] => (a: A) => (a, Set(a))))
    println(found([A <: An] => (l: List[A]) => l.headOption.getOrElse(new Dog)).n)
    def bounded[T <: Dog](t: T): String = found([A <: T] => (l: List[A]) => t).n
    println(bounded(new Dog))
  }
}
