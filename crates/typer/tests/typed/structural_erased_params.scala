import scala.reflect.Selectable.reflectiveSelectable

object StructuralErasedParams {
  object Opq {
    opaque type O = String
    opaque type N = Int
    class Holder {
      def f(o: O): String = o
      def n(x: N): Int = x
    }
    def mk: O = "s"
    def mkN: N = 1
  }
  class Plain {
    def unit(u: Unit): String = "unit"
    def nul(x: Null): String = "null"
  }

  def opaque(h: { def f(o: Opq.O): String; def n(x: Opq.N): Int }) = h.f(Opq.mk) + h.n(Opq.mkN)
  def plain(p: { def unit(u: Unit): String; def nul(x: Null): String }) = p.unit(()) + p.nul(null)
}
