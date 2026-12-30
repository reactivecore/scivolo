import scala.compiletime.testing.*

object Lib { inline def checks(inline code: String): Boolean = typeChecks(code) }
object O { val x = 1; val z = 2; private val p = 3; class K; type Al = Int }
object Gs { val x = 1; val other = 2; given one: Int = 2; implicit val old: String = "s" }
class S { val s = 1; private val hid = 2 }
trait T { self: S =>
  def f = List(typeChecks("nope"), typeChecks("s"), typeChecks("s + t"), typeChecks("s + q"))
  def g = List(typeChecks("new Nope"), typeChecks("hid"), typeChecks("nop()"), Lib.checks("nope"))
  def t = 2
}
trait Q { type A; val e: Int }
trait U { this: Q { def nn: Int } =>
  def f = List(typeChecks("e"), typeChecks("ey"), typeChecks("val a: A = ???"), typeChecks("val a: B = ???"))
}
trait V { this: U & Q => def g = List(typeChecks("e"), typeChecks("f"), typeChecks("ff")) }
class W extends Q { type A = Int; val e = 1; def nn = 2 }
trait G[X] { self: X => def g = List(typeChecks("e"), typeChecks("nope")) }

/** `typeChecks` of names that nothing binds, in classes with self types and beside imports that rename or
  * hide a member of that name. */
object checkedunknownnames {
  def main(args: Array[String]): Unit = {
    val st = new S with T
    println(st.f)
    println(st.g)
    println((new W with U).f)
    println((new W with U with V).g)
    println((new Q with G[Q] { type A = Int; val e = 1 }).g)

    def givens = {
      import Gs.given
      println(List(typeChecks("x"), typeChecks("old"), typeChecks("one"), typeChecks("two")))
      println(typeCheckErrors("othe").map(_.message))
    }
    def renamed = {
      import Gs.{x as y, given}
      println(List(typeChecks("x"), typeChecks("y"), typeChecks("one")))
    }
    givens
    renamed

    import O.x as y
    println(List(typeChecks("x"), typeChecks("y"), typeChecks("z"), typeChecks("O.x"), typeChecks("p")))
    println(Lib.checks("x"))
    import O.{x as _, *}
    println(List(typeChecks("x"), typeChecks("y"), typeChecks("z"), typeChecks("new K"), typeChecks("p")))
    import O.{K as L, Al as Bl}
    println(List(typeChecks("new L"), typeChecks("val a: Bl = 1"), typeChecks("val a: Cl = 1")))
  }
}
