/** `==` and `!=` of a library's opaque types of `Double` and `Float`, which compare as the primitive
  * types do: of values, captured variables, tagged and applied opaque types, in inline methods.
  */
import lib.*

object Test {
  def main(args: Array[String]): Unit = {
    val (o, g) = (Own.mk(Double.NaN), Own.tag(Double.NaN))
    println((o == o, o != o, g == g, g != g, Own.tag(0.0) == Own.tag(-0.0)))

    val (d, t, l, f) = (Dbl.mk(Double.NaN), Dbl.tag(Double.NaN), Dbl.of[Int](Double.NaN), Flt.mk(Float.NaN))
    println((d == d, d != d, t == t, t != t, l == l, l != l, f == f))
    println((Dbl.mk(0.0) == Dbl.mk(-0.0), Dbl.tag(0.0) == Dbl.tag(-0.0), Dbl.of[Int](0.0) == Dbl.of[Int](-0.0)))
    println((Dbl.same(d, d), Dbl.differ(t, t), Flt.same(f, f), Dbl.same(Dbl.mk(0.0), Dbl.mk(-0.0))))

    var v = Own.mk(1)
    var w = Dbl.tag(1)
    val set = () => { v = o; w = t }
    set()
    println((v == v, v != v, w == w, w != w))
  }
}
