//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.Source.*

final class Loc(val at: String)
object Loc:
  inline given Loc = Loc(location)

transparent inline def tid[A](a: A): A = a
transparent inline def via(inline s: String): String = s

object ExpansionPositions:
  val a = tid(location)
  val b = summon[Loc].at
  val c = via(tid(location))
  val d = tid(tid(line))
  val e = tid(summon[Loc].at)
