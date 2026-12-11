//> using options --fresh -classpath tests/macros/lib/macros.jar
import scala.compiletime.testing.typeCheckErrors

object CompletingCaughtErrors:
  val a = typeCheckErrors("macrolib.Cyclic.caught(\"Throwable\")")
