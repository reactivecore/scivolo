//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.Terms.*
import scala.concurrent.duration

type Alias = scala.concurrent.duration.FiniteDuration
object O:
  type Inner = List[Int]

inline def ts[T]: String = typeStructure[T]
inline def ts2[T]: String = ts[T]
inline def tsOpt[T]: String = typeStructure[Option[T]]

object TypeArgPaths:
  val a = ts[Alias]
  val b = ts[duration.Duration]
  val c = ts[O.Inner]
  val d = ts2[scala.concurrent.duration.Duration]
  val e = tsOpt[duration.FiniteDuration]
  val f = ts[List[duration.Duration]]
  val g = ts[Int]
  val h = typeStructure[Alias]
  val i = ts2[Map[String, scala.concurrent.duration.Duration]]
