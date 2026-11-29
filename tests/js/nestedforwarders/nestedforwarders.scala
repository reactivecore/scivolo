//> using options -scalajs-genStaticForwardersForNonTopLevelObjects

class C {
  class D
  object D {
    def f(): Int = 1
  }
}

trait T
object T {
  object U {
    def u(): Int = 4
  }
  trait U
  object V {
    def v(): Int = 8
  }
  class V
  object W {
    def w(): Int = 16
  }
}

object Nestedforwarders {
  def m(): Int = {
    class E
    object E {
      def g(): Int = 2
    }
    E.g() + new E().hashCode() * 0
  }

  def main(args: Array[String]): Unit = {
    val c = new C
    println(c.D.f() + m() + T.U.u() + T.V.v() + T.W.w())
  }
}
