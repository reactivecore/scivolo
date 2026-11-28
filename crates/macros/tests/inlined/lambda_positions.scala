//> using options --fresh -classpath tests/macros/lib/macros.jar -experimental
import macrolib.Rpc.*

object LambdaPositions:
  def both(): Int = lambdas()
