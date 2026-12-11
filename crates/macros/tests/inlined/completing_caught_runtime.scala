//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.Cyclic

object CompletingCaughtRuntime:
  val runtime = Cyclic.caught("RuntimeException")
