class Boom(val code: Int) extends RuntimeException("boom " + code)

object Tries {
  var log = ""

  def fail(i: Int): Int =
    if (i < 0) throw new Boom(i)
    else if (i == 0) throw new IllegalStateException("zero")
    else i

  def typed(i: Int): Int =
    try fail(i)
    catch { case e: Boom => e.code * 10 }

  def chain(i: Int): String =
    try {
      fail(i)
      "ok " + i
    } catch {
      case e: Boom => "boom " + e.code
      case _: IllegalStateException => "state"
    } finally {
      log = log + "c" + i
    }

  def wildcard(i: Int): Int =
    try fail(i)
    catch { case _ => 7 }

  def bound(i: Int): String =
    try "v" + fail(i)
    catch { case t: Throwable => t.getMessage }

  def exception(i: Int): String =
    try "v" + fail(i)
    catch { case e: Exception => "exception" }

  def stat(i: Int): Unit =
    try {
      log = log + "s"
      fail(i)
    } catch { case e: Boom => log = log + "b" }

  def onlyFinally(i: Int): Int =
    try fail(i) + 1
    finally log = log + "f"

  def nested(i: Int): Int =
    try {
      try fail(i)
      finally log = log + "i"
    } catch {
      case e: Boom => -1
    } finally {
      log = log + "o"
    }

  def rethrown(i: Int): String =
    try {
      try "v" + fail(i)
      catch { case e: Boom => "boom" }
    } catch { case e: IllegalStateException => "outer " + e.getMessage }

  def main(args: Array[String]): Unit = {
    println(typed(3))
    println(typed(-2))
    println(chain(1))
    println(chain(-4))
    println(chain(0))
    println(wildcard(0))
    println(wildcard(5))
    println(bound(0))
    println(bound(2))
    println(exception(-1))
    stat(-1)
    stat(1)
    println(onlyFinally(2))
    println(nested(-1))
    println(nested(4))
    println(rethrown(-1))
    println(rethrown(0))
    println(log)
  }
}
