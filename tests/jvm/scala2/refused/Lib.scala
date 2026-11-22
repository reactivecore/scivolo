package refused

trait A extends Any {
  def b: B = new B(1)
}

class B(val n: Int) extends A {
  implicit def sized(x: { def at(i: Int): Int }): Int = 0
}

class C {
  def b: B = new B(2)
}

object AObj extends A

object Lib {
  def fbounded(x: T forSome { type T <: Comparable[T] }): Int = 0
  def struct(x: { def apply(i: Int): Int }): Int = x.apply(0)
  private[refused] def secret: Int = 7
}

object Outer {
  object Deep {
    def same(s: String): s.type = s
  }
}
