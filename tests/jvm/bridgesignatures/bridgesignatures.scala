object bridgesignatures {
  class G[A] {
    trait T1 { def t1: Int = 1; trait T2 { def t2: Int = t1 } }
    class C1 extends T1
  }
  def main(args: Array[String]): Unit = {
    val g = new G[Int]; val c = new g.C1; val an = new c.T2 {}
    val ms = an.getClass.getDeclaredMethods.filter(_.getName.contains("outer"))
    println(ms.map(m => scala.util.Try(m.getGenericReturnType.toString).toString).sorted.mkString(" "))
  }
}
