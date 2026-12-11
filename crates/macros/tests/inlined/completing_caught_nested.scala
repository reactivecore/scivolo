//> using options --fresh -classpath tests/macros/lib/macros.jar

import macrolib.Cyclic

object CompletingCaughtNested:
  val nested = Cyclic.caught("nested")
