// Candidates no rule ranks, tried in the order dotty lists them: those of a block or of parameters the
// last defined first, imported ones as the import names them.
import scala.reflect.ClassTag

trait N[+T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
trait Top; trait P1 extends Top; trait P2 extends Top
class X extends P1, P2; class Y extends P1; class Z extends P2

object A {
  given x: N[X] = mk("x")
  given y: N[Y] = mk("y")
  given z: N[Z] = mk("z")
  given m1: N[P1] = mk("m1")
  given m2: N[P2] = mk("m2")
}

object Blocks {
  def lastY: String = {
    given m1: N[P1] = mk("m1"); given m2: N[P2] = mk("m2")
    given z: N[Z] = mk("z"); given y: N[Y] = mk("y"); given x: N[X] = mk("x")
    summon[N[Top]].n
  }
  def lastZ: String = {
    given m1: N[P1] = mk("m1"); given m2: N[P2] = mk("m2")
    given y: N[Y] = mk("y"); given z: N[Z] = mk("z"); given x: N[X] = mk("x")
    summon[N[Top]].n
  }
}

object Imports {
  def yFirst: String = { import A.{x, y, z, m1, m2}; summon[N[Top]].n }
  def zFirst: String = { import A.{x, z, y, m1, m2}; summon[N[Top]].n }
}

object Equalities {
  class A
  object G {
    given c1: CanEqual[A, String] = CanEqual.derived
    given c2: CanEqual[A, Int] = CanEqual.derived
  }
  def right[R](using c: CanEqual[A, R])(using t: ClassTag[R]): String = t.toString
  def intFirst: String = { import G.{c2, c1}; right }
  def stringFirst: String = { import G.{c1, c2}; right }
  def parameters(using CanEqual[A, String], CanEqual[A, Int]): String = right
}

object candidateorder {
  def main(args: Array[String]): Unit = {
    println(Blocks.lastY + " " + Blocks.lastZ)
    println(Imports.yFirst + " " + Imports.zFirst)
    println(Equalities.intFirst + " " + Equalities.stringFirst)
    println(Equalities.parameters(using CanEqual.derived, CanEqual.derived))
  }
}
