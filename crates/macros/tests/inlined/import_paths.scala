//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.Terms.*
import scala.concurrent.{duration => dur}
import scala.concurrent.duration.Duration.Zero
import scala.math.Pi
import scala.collection.immutable as imm

object G:
  given gi: Int = 1
  val v: String = "v"
  object N:
    val w = 2

object Probe:
  val a = termTypeStructure(dur.Duration)
  val b = termTypeStructure(Zero)
  val c = termTypeStructure(Pi)
  val d = termTypeStructure(imm.Nil)
  val e =
    import scala.concurrent.duration.*
    termTypeStructure(Duration) + termTypeStructure(Duration.Inf)
  val f =
    import scala.concurrent.duration.Duration.*
    termTypeStructure(Inf)
  val g =
    import G.given
    termTypeStructure(gi)
  val h =
    import G.*
    termTypeStructure(v) + termTypeStructure(N.w)
  val i =
    import G.N
    termTypeStructure(N)
  val j =
    import G.{v => vv}
    termTypeStructure(vv)
  val k =
    import scala.concurrent.duration
    val duration = "local"
    termTypeStructure(duration)
  val l =
    import scala.math.*
    termTypeStructure(Pi) + termTypeStructure(E)
  val m =
    val g = G
    import g.*
    termTypeStructure(v)
  val n = typeStructure[dur.Duration]
  val o = typeStructure[imm.List[Int]]
  val p =
    import scala.concurrent.duration.*
    typeStructure[Duration] + typeStructure[FiniteDuration]
  val q = termTypeStructure(math.E)
  val r = termTypeStructure(scala.math.E)
