import scala.language.implicitConversions

object tools:
  private object resultWrapper:
    opaque type WrappedResult[T] = T
    def unwrap[T](x: WrappedResult[T]): T = x
    def wrap[T](x: T): WrappedResult[T] = x
  type WrappedResult[T] = resultWrapper.WrappedResult[T]
  def WrappedResult[T](x: T): WrappedResult[T] = resultWrapper.wrap(x)
  def result[T](using x: WrappedResult[T]): T = resultWrapper.unwrap(x)

object Formatting:
  opaque type Shown = Any
  object Shown:
    given [A]: Conversion[A, Shown] = a => a

import tools.*, Formatting.*

extension (sc: StringContext) def i(args: Shown*): String = sc.s(args.map(_.toString)*)

extension [T](x: T)
  def showing[U](op: WrappedResult[U] ?=> String)(using c: Conversion[T, U] | Null = null): T =
    val obj = if c == null then x.asInstanceOf[U] else c(x)
    println(op(using WrappedResult(obj)))
    x

object sized:
  given Conversion[List[Int], Int] = _.size
  def run(): Unit = println(List(4, 5).showing(i"size $result"))

class Box[A](val a: A)
def describe[A](a: A)(using b: Box[A] = Box[A](a)): String = s"box ${b.a}"
def greet()(implicit s: String = "World"): String = s"hello $s"

@main def showingdefaults =
  println(List(1).showing(i"got $result"))
  sized.run()
  println(describe(3))
  locally:
    given Box[Int] = Box(7)
    println(describe(3))
  println(greet())
