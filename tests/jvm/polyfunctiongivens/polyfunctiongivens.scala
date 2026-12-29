// The bounds of the type parameters of a polymorphic function type are compared without fixing the
// open type variables in them, and its erased parameters must be the same.

trait N[T](val name: String)

trait Low {
  given low: [T] => N[T]("low")
}

object N extends Low {
  given upper: [X] => N[[A <: X] => A => A]("upper")
  given lower: [X] => N[[A >: X] => List[A] => A]("lower")
  given two: [X, Y] => N[[A <: X, B <: Y] => (A, B) => A]("two")
  given fbound: [F[_]] => N[[A <: F[A]] => Vector[A] => A]("fbound")
  given byParam: [Y] => N[[A, B <: List[A]] => (A, B) => Y]("byParam")
  given result: [X] => N[[A <: String] => Set[A] => X]("result")
  given context: [X] => N[[A] => Seq[A] => X ?=> A]("context")
  given contextResult: [X] => N[[A] => Option[A] => Int ?=> X]("contextResult")
}


def find[T](using n: N[T]): Unit = println(n.name)

def generic[X]: Unit = find[[A <: X] => A => A]

object Checks {
  import scala.compiletime.testing.typeChecks

  val results = List(
    typeChecks("(f: [A] => A => A) => (f: [A <: Int] => A => A)"),
    typeChecks("(f: [A] => A => A) => (f: [A] => A => Any)"),
    typeChecks("(f: [A <: AnyRef] => A => A) => (f: [A <: String] => A => A)"),
    typeChecks("(f: [A <: AnyRef] => List[A] => A) => (f: [A <: String] => List[A] => A)"),
    typeChecks("(f: [A <: String] => List[A] => A) => (f: [A <: AnyRef] => List[A] => A)"),
    typeChecks("(f: [A >: Int] => List[A] => A) => (f: [A >: AnyVal] => List[A] => A)"),
    typeChecks("(f: [F[_]] => F[Int] => F[Int]) => (f: [G[_] <: Seq[?]] => G[Int] => G[Int])")
  )
}

@main def polyfunctiongivens(): Unit = {
  find[[A <: Int] => A => A]
  find[[A] => A => A]
  find[[A >: Int] => List[A] => A]
  find[[A <: Int, B <: String] => (A, B) => A]
  find[[A <: Comparable[A]] => Vector[A] => A]
  find[[A, B <: List[A]] => (A, B) => Int]
  find[[A <: String] => Set[A] => Int]
  find[[A] => Seq[A] => Int ?=> A]
  find[[A] => Option[A] => Int ?=> String]
  generic[Int]

  val given_ : N[[A <: Int] => A => A] = N.upper[Int]
  println(given_.name)
  println(Checks.results.mkString(" "))
}
