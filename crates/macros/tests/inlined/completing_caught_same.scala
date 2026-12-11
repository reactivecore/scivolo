//> using options --fresh -classpath tests/macros/lib/macros.jar

import macrolib.Cyclic

object CompletingCaughtSame:
  val same = Cyclic.caught("same")
