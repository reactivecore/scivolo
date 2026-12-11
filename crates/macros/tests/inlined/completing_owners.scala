//> using options --fresh -classpath tests/macros/lib/macros.jar
import scala.compiletime.testing.typeCheckErrors

object CompletingOwners:
  val a = typeCheckErrors("macrolib.Symbols.owners")
