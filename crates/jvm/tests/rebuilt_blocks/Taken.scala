object Use {
  def t(i: Int): Int = { print(s"$i "); i }
  class K { val m = M.opVal { val a = t(6); a + a }; lazy val l = M.opVal(t(8)); def d = M.gVal { val a = t(9); a } }
  @main def run(): Unit = {
    println(M.opVal { val a = t(6); a + a })
    println(M.opInl { val a = t(6); a + a })
    println(M.opInl { lazy val a = t(6); a + a })
    println(M.opVal(t(6)))
    println(M.opVal(6))
    val x = t(5)
    println(M.opVal(x))
    println(M.gVal { val a = t(6); a + a })
    println(M.oVal { val a = t(6); a + a })
    println(M.cVal { val a = t(6); a + a })
    println(M.two { val a = t(6); a + a })
    println(M.plain { val a = t(6); a + a })
    println(M.inInlined { val a = t(6); a + a })
    println(M.made { val a = t(6); a + a })
    println(M.rec { val a = t(6); a + a })
    val k = new K
    println(k.m + k.l + k.l + k.d)
  }
}
