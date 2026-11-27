//> using options --fresh -classpath tests/macros/lib/macros.jar -experimental
import macrolib.Rpc.*

object LetOwners:
  def let(): Int = letIn()
