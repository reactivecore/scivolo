//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.Cyclic

object CompletingCaughtString:
  val string = Cyclic.caught("string")
