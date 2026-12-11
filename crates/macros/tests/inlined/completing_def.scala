//> using options --fresh -classpath tests/macros/lib/macros.jar
import scala.compiletime.testing.typeCheckErrors

object CompletingDef:
  def f = typeCheckErrors("macrolib.Symbols.owners")
