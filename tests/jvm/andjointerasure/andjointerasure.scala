trait Lo { type L >: Null <: AnyRef }
trait Lo2 { type L <: CharSequence }
class G[T]
trait GT extends G[Int]
trait N1 { type Q <: G[Int] }
trait N2 { type Q <: GT }
class Both extends Lo with Lo2 with N1 with N2 { type L = String; type Q = GT }

object andjointerasure {
  def l1[T <: Lo & Lo2](t: T)(a: t.L): t.L = a
  def l2[T <: Lo2 & Lo](t: T)(a: t.L): t.L = a
  def g1[T <: N1 & N2](t: T)(a: t.Q): t.Q = a
  def g2[T <: N2 & N1](t: T)(a: t.Q): t.Q = a
  def main(args: Array[String]): Unit = {
    val b = Both()
    println(l1(b)("ab").length + l2(b)("c").length)
    println(g1(b)(new GT {}) != null && g2(b)(new GT {}) != null)
  }
}
