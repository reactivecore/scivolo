//> using options --fresh -classpath tests/macros/lib/macros.jar
import scala.compiletime.testing.typeCheckErrors

class CompletingBase:
  def a(x: Int): Int = x

object CompletingOverridden extends CompletingBase:
  val a = typeCheckErrors("""macrolib.Symbols.membersOf("allOverriddenSymbols")""")
