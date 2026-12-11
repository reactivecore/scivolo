//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.Cyclic

object CompletingCaughtDef:
  def all = Cyclic.caught("all")
