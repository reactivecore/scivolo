/** Classes in code a constant condition never runs, which use the parameters and locals around them. */
object deadbranchclasses {
  final val Debug = false
  inline val Fast = true
  class Log { def info(s: String): Unit = println(s) }
  trait S { def area: Int }

  def logged(name: String): Unit = {
    if (Debug) {
      val log = new Log { override def info(s: String): Unit = println(name + s) }
      log.info("x")
    }
    println("done")
  }
  def anonymous(a: Int): S = if (false) new S { def area = a } else null
  def named(a: Int): S = if (Fast) null else { class C extends S { def area = a }; new C }
  def condition(a: Int): Boolean = Debug && { val s = new S { def area = a }; s.area > 1 }
  def either(a: Int): Boolean = Fast || { object O extends S { def area = a }; O.area > 1 }
  def nested(a: Int): Int = {
    class Outer { def n = if (Debug) { class Inner { def m = a + k }; new Inner().m } else k; val k = 3 }
    new Outer().n + a
  }
  /** Both a dropped and a kept class, whose names count on. */
  def kept(a: Int): String = {
    val s = if (Debug) new S { def area = a } else new S { def area = a * 2 }
    val t = if (Debug) (n: Int) => n + a else (n: Int) => n * a
    s"${s.area} ${t(5)}"
  }

  def main(args: Array[String]): Unit = {
    logged("n"); println(anonymous(1)); println(named(1))
    println(condition(2)); println(either(0)); println(nested(4)); println(kept(3))
  }
}
