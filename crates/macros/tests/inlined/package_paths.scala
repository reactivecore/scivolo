//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.Terms.*
import scala.concurrent.duration
import scala.collection.immutable.Nil

inline def forwarded[T](inline x: T): String = termTypeStructure(x)
inline def forwardedByValue[T](x: T): String = termTypeStructure(x)

object PackagePaths:
  val a = termTypeStructure(scala.concurrent.duration.Duration.Zero)
  val b = termTypeStructure(scala.concurrent.duration.Duration)
  val c = termTypeStructure(scala.Predef)
  val d = termTypeStructure(scala.collection.immutable.Nil)
  val e = forwarded(scala.concurrent.duration.Duration.Zero)
  val f = forwardedByValue(scala.collection.immutable.Nil)
  val g = termTypeStructure(scala.math.Pi)
  val h = termTypeStructure(math.Pi)
  val i = termTypeStructure(duration.Duration)
  val j = termTypeStructure(_root_.scala.concurrent.duration.Duration)
  val k = termTypeStructure(Nil)
  val l = forwarded(duration.Duration.Zero)
  val m = typeStructure[scala.concurrent.duration.Duration]
  val n = typeStructure[duration.Duration]
  val o = typeStructure[_root_.scala.collection.immutable.List[Int]]
  val p = typeStructure[Option[scala.concurrent.duration.Duration]]
