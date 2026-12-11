//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.Cyclic

object CompletingCaught:
  val all = Cyclic.caught("all")
