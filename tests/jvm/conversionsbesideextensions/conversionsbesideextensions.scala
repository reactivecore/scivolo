import scala.language.implicitConversions

class D
given dd: D = D()

class N[T]
object N:
  given N[Int] = N()
  given N[String] = N()

class P[T]

class M(val n: String):
  def run(using d: D)(f: Int => Int): String = s"$n ${f(1)}"
  def both(using d: D)(f: (Int, Int) => Int): String = s"$n ${f(1, 2)}"

// The extension methods' own givens are ambiguous or missing.
class A
object A:
  given c0: (d: D) => Conversion[A, M] = _ => M("conversion")
  extension (x: A)
    def run[B](using n: N[B])(f: Int => B): String = "extension"
    def both[B](using n: P[B])(f: Int => B): String = "extension"

class T
object T:
  extension (x: T) def as[B](using n: N[B])(using d: D): String = "as"

class Box[+X]
class Of[X](val n: String)
object Of:
  given any: [X] => Of[Seq[X]] = Of("seq")
  given list: [X] => Of[List[X]] = Of("list")
object Boxes:
  extension [X](b: Box[X]) def of(using o: Of[X]): String = o.n
given Boxes.type = Boxes

class A1
object Outer:
  implicit def c1(x: A1): M = M("implicit def")
  extension (x: A1) def run[B](using n: N[B])(f: Int => B): String = "extension"
  object Inner:
    def run: String = A1().run((x: Int) => x)

@main def conversionsbesideextensions(): Unit =
  val typed: String = A().run((x: Int) => x)
  val untyped: String = A().run(x => x + 1)
  val both: String = A().both(_ + _)
  println(typed)
  println(untyped)
  println(both)
  println(A().both((x, y) => x * y))
  println(Outer.Inner.run)
  println(Box[List[Int]]().of)
  // Type arguments decide between the givens of the type parameters in scope.
  println(typeApplied[Int, String])

def typeApplied[X, Y](using N[X], N[Y]): String = T().as[X] + T().as[Y]
