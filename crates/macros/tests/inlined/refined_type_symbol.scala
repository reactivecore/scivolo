//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.Symbols.*

case class Circle(r: Double)

object RefinedTypeSymbol:
  val a = flagsOf[Circle { type T = Int }]
