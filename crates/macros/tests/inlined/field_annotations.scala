//> using options --fresh -classpath tests/macros/lib/macros.jar -experimental
import macrolib.Searches

class V[T](val x: T)
class poly[T](v: V[T]) extends scala.annotation.StaticAnnotation

case class P(@poly(V("a"): V[String]) name: String, @poly(V(1)) n: Int)

object Use:
  val shown = Searches.fieldAnnotationsOf[P]
