//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.Cyclic

object CompletingCaughtWrapped:
  val wrapped = Cyclic.caught("wrapped")
