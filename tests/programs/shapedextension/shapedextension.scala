//> using scala 3.9.0

class Box[T]

trait Query[T] {
  def map[P](f: Box[T] => P): String = "member"
}

object Query {
  extension [A, B](q: Query[(A, B)]) def map[P](f: (Box[A], Box[B]) => P): String = "extension of two"
  extension [A, B, C](q: Query[(A, B, C)]) def map[P](f: (Box[A], Box[B], Box[C]) => P): String =
    "extension of three"
}

object shapedextension {
  def main(args: Array[String]): Unit = {
    val two = new Query[(Int, String)] {}
    val three = new Query[(Int, String, Boolean)] {}
    println(two.map(x => 1))
    println(two.map((a, b) => 2))
    println(three.map((a, b, c) => 3))
    println(two.map { (a, b) => 4 })
  }
}
