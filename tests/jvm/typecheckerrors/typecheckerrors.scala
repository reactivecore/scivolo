import scala.compiletime.testing.*

transparent inline def compileError(inline expr: String): Unit =
  println(typeCheckErrors(expr))

object Test:
  def main(args: Array[String]): Unit =
    compileError("""compileError("1" * 2).check("")""")
    println(typeCheckErrors("1 +"))
    println(typeCheckErrors("val x: Int = \"a\"\nmissing"))
    println(typeCheckErrors("def f(: Int = 1"))
    println(typeCheckErrors("List(1).foo; 1.bar"))
    println(typeCheckErrors("1 }"))
    println(typeCheckErrors("1 + 1"))
    val s = "y"
    println(typeCheckErrors(s))
