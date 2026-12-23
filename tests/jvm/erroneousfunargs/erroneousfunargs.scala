import scala.compiletime.testing.typeCheckErrors

trait Sh[A]
class Plain
class Wrap:
  def c(x: Int)(y: Int): Int = x + y
def sh[A](a: A)(using Sh[A]): Int = 1

@main def erroneousfunargs(): Unit =
  val errors = typeCheckErrors("Wrap().c(sh(new Plain))(sh(new Plain))")
  println(errors.size)
  errors.foreach(e => println(e.message.split(" of type ")(0)))
  println(typeCheckErrors("undefinedFunctionZ(sh(new Plain))").size)
  println(typeCheckErrors("{ def broken = undefinedValueZ; broken(sh(new Plain)) }").size)
