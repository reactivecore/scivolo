//> using options --fresh -classpath tests/macros/lib/macros.jar
import scala.compiletime.testing.typeCheckErrors

object CompletingValDef:
  val a = typeCheckErrors("""macrolib.Symbols.membersOf("valDef")""")
