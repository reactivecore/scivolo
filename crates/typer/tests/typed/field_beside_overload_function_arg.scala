case class Log(doLog: (String, Throwable) => Unit) {
  def doLog(f: (String, Throwable) => Unit): Log = copy(doLog = f)
}

class Fields {
  val g: (Int => Int) => Int = h => h(2)
  def g(a: Int, b: Int): Int = a + b
}

object Use {
  val log = Log((_, _) => ()).doLog((m, e) => println(m + e.getMessage))
  def run = log.doLog("a", new Exception("b"))
  def field = Fields().g(x => x * 10)
}
