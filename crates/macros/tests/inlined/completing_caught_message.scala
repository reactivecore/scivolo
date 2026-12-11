//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.Cyclic

object CompletingCaughtMessage:
  val message = Cyclic.caught("message")
