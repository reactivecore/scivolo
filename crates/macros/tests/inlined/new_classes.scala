//> using options --fresh -classpath tests/macros/lib/macros.jar -experimental
import macrolib.Rpc.*

object NewClasses:
  def svc(): Int = make().run()
