package fieldoverload

case class Log(doLog: (String, Throwable) => Unit) {
  def doLog(f: (String, Throwable) => Unit): Log = copy(doLog = f)
}

case class Opts(fileFilter: List[String] => Boolean) {
  def fileFilter(f: List[String] => Boolean): Opts = copy(fileFilter = f)
}

class Fields {
  val f: Int => Int = _ + 1
  def f(s: String): Int = s.length
  val g: (Int => Int) => Int = h => h(2)
  def g(a: Int, b: Int): Int = a + b
}

object fieldoverload {
  def main(args: Array[String]): Unit = {
    val log = Log((_, _) => ()).doLog((m, e) => println(m + e.getMessage))
    log.doLog("a", new Exception("b"))
    val v = Fields()
    println(v.f(1))
    println(v.f("abc"))
    println(v.g(x => x * 10))
    println(v.g(1, 2))
    val o = Opts(_ => true).fileFilter(_.exists(_.contains("2")))
    println(o.fileFilter(List("a2")))
    println(o.fileFilter(List("a1")))
  }
}
