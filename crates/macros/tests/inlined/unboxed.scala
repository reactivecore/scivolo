//> using options --fresh -classpath tests/macros/lib/macros.jar -experimental
import macrolib.Box
import macrolib.Rpc.*

object Unboxed:
  def unboxed(): String = unbox(new Box[String] { def get = "42" })
