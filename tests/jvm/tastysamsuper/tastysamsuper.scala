// Lambdas for traits read from TASTy whose super calls have super accessors, and for a trait with
// an abstract inline method (#1271, upstream bug 122).
import lib.*

object Main {
  def main(args: Array[String]): Unit = {
    val f: F = x => x * 3
    val h: H = x => x * 3
    val v: V = x => x * 3
    val i: I = x => x * 2
    println(s"${f(1) + f.h(2)} ${h(1) + h.h(2)} ${v(1) + v.h(2)} ${i.g(4)}")
  }
}
