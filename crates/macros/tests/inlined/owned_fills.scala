//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.OwnedFills

object OwnedFillsUse:
  def run(): Int =
    val f = OwnedFills.plusOne
    f(3)
