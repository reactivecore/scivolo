// A local trait with a super call in an inline method of a library, inlined: the class mixing it in implements its
// super accessor (#1264).
object inlinedtraitsuper {
  def main(args: Array[String]): Unit = {
    val x = 2
    println(Lib.mk(x + 1))
  }
}
