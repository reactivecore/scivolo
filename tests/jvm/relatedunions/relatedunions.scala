// Type patterns with wildcards and type variables against unions of related or opaque types.

import Result.Success

final class Failure[+E](val error: E)
class Box[T](val v: T)
object IntBox extends Box[Int](1)
final class Pair[A, B](val a: A, val b: B) extends Box[A](a)

opaque type Result[+E, +A] = Success[A] | Failure[E]

object Result {
  opaque type Success[+A] = A

  def failure[E](e: E): Result[E, Nothing] = new Failure(e)
  def success[A](a: A): Result[Nothing, A] = a

  extension [E, A](self: Result[E, A]) {
    def show: String = self match {
      case f: Failure[?] => s"failure ${f.error}"
      case a => s"success $a"
    }
    def errors: List[E] = self match {
      case f: Failure[e] => List(f.error.asInstanceOf[E])
      case _ => Nil
    }
  }
}

def related[T](u: Box[T] | IntBox.type): Any = u match {
  case b: Box[t] => b.v
}

def pairs[A, B](u: Box[A] | Pair[A, B]): Any = u match {
  case p: Pair[a, b] => p.b
  case b: Box[a] => b.v
}

def held(u: Box[Int] | IntBox.type): Any = u match {
  case b: Box[t] => b.v
}

@main def relatedunions(): Unit = {
  println(Result.failure("no").show)
  println(Result.success(3).show)
  println(Result.failure("no").errors)
  println(Result.success(3).errors)
  println(related(Box("b")))
  println(related(IntBox))
  println(pairs(Pair(1, "two")))
  println(pairs(Box(4)))
  println(held(IntBox))
}
