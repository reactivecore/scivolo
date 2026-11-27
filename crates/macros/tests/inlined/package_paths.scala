//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.Terms.*

inline def forwarded[T](inline x: T): String = termTypeStructure(x)
inline def forwardedByValue[T](x: T): String = termTypeStructure(x)

object PackagePaths:
  val a = termTypeStructure(scala.concurrent.duration.Duration.Zero)
  val b = termTypeStructure(scala.concurrent.duration.Duration)
  val c = termTypeStructure(scala.Predef)
  val d = termTypeStructure(scala.collection.immutable.Nil)
  val e = forwarded(scala.concurrent.duration.Duration.Zero)
  val f = forwardedByValue(scala.collection.immutable.Nil)
