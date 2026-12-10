//> using options --fresh -classpath tests/macros/lib/macros.jar
import scala.compiletime.testing.typeCheckErrors

object CompletingWiden:
  val a = typeCheckErrors("""macrolib.Symbols.membersOf("widen")""")
