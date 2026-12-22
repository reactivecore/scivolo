package lib

trait G { def apply(x: Int): Int = x }
trait F extends G { override def apply(x: Int): Int = super.apply(x) + 1; def h(x: Int): Int }
trait H extends F
trait V extends G { val k = 1; override def apply(x: Int): Int = super.apply(x) + k; def h(x: Int): Int }
trait I {
  inline def k: Int
  def g(x: Int): Int
}
