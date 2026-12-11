trait Shower[T]:
  def show: String

trait Base:
  def tag(n: Int): String = "t-" + n
  inline def derived[T]: Shower[T] =
    val d = new Shower[T]:
      def show = tag(1)
    println(d.show)
    d

trait Deriving extends Base:
  inline implicit def make[T]: Shower[T] = derived[T]

object auto extends Deriving

import auto.*

class Suite(p: String):
  private val shown = List(implicitly[Shower[Int]])
  println(p)

@main def ctorlocalproxy(): Unit =
  Suite("p:")
