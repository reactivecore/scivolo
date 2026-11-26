//> using scala 3.9.0
import scala.language.implicitConversions

trait Path[R, T] { def name: String }

trait Build[T] {
  type Root
  type Combined
  def build(from: T): Path[Root, Combined]
}

object Build {
  type Aux[T, C, R] = Build[T] { type Combined = C; type Root = R }
  given empty[R]: Aux[EmptyTuple, EmptyTuple, R] = new Build[EmptyTuple] {
    type Combined = EmptyTuple
    type Root = R
    def build(from: EmptyTuple): Path[R, EmptyTuple] = new Path[R, EmptyTuple] { def name = "empty" }
  }
}

object Path {
  implicit def fromTuple[T](in: T)(using b: Build[T]): Path[b.Root, b.Combined] = b.build(in)
}

object dependentconversion {
  def main(args: Array[String]): Unit = {
    val empty: Path[Int, EmptyTuple] = EmptyTuple
    println(empty.name)
  }
}
