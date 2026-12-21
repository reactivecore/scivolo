import scala.compiletime.testing.typeCheckErrors
import Macros.checked

object inlinedmacroerrors {
  inline def errs(inline s: String) = typeCheckErrors(s).map(e => (e.message, e.lineContent, e.column))
  transparent inline def terrs(inline s: String) =
    typeCheckErrors(s).map(e => (e.message, e.lineContent, e.column))
  inline def compileErrors(inline code: String): String =
    typeCheckErrors(code).map(e => s"error: ${e.message}\n${e.lineContent}\n${" " * e.column}^").mkString("\n")

  def main(args: Array[String]): Unit = {
    println(typeCheckErrors("Macros.fail(1)").map(e => (e.message, e.lineContent, e.column)))
    println(errs("Macros.fail(1)"))
    println(errs("""checked"x/y""""))
    println(compileErrors("""checked"/x/y""""))
    println(compileErrors("""checked"x/y""""))
    println(errs("val x: Int = \"s\""))
    println(terrs("Macros.tfail(3)"))
    println(typeCheckErrors("Macros.tfail(3)").map(e => (e.message, e.lineContent, e.column)))
  }
}
