import scala.compiletime.*

object Inlinearggivens {
  trait TC[A] { def name: String }
  object TC:
    given TC[Long] with { def name = "global" }

  inline def sf: String = summonFrom { case t: TC[Long] => t.name }
  inline def si: String = summonInline[TC[Long]].name

  transparent inline def inlineParam(inline s: String): String =
    given TC[Long] with { def name = "body" }
    s
  transparent inline def byName(s: => String): String =
    given TC[Long] with { def name = "body" }
    s
  inline def plainInline(inline s: String): String =
    given TC[Long] with { def name = "body" }
    s
  transparent inline def twoGivens(inline s: String): String =
    given a: TC[Long] with { def name = "a" }
    given b: TC[Long] with { def name = "b" }
    s

  def main(args: Array[String]): Unit = {
    println(inlineParam(sf))
    println(byName(sf))
    println(plainInline(sf))
    locally:
      given TC[Long] with { def name = "site" }
      println(inlineParam(sf))
      println(byName(sf))
    println(twoGivens(si))
  }
}
