import scala.compiletime.testing.typeCheckErrors

object typecheckerrorslist:
  def main(args: Array[String]): Unit =
    println(Shape.of(typeCheckErrors("1 + 1")))
    println(Shape.of(typeCheckErrors("val x: Int = \"a\"")))
