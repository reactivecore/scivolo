import scala.collection.mutable

case class Addr(index: Int) extends AnyVal

class Reader:
  var pos = 3
  def currentAddr: Addr = Addr(pos)

object Trace:
  var depth = 0
  inline def trace[T](info: String)(inline op: => T): T =
    val traced = info.nonEmpty
    try
      if traced then depth += 1
      op
    finally
      if traced then depth -= 1

class Unpickler(reader: Reader):
  import reader.*
  val treeAtAddr = mutable.HashMap[Addr, String]()
  def complete(name: String): Unit =
    treeAtAddr(currentAddr) =
      Trace.trace(s"read $name"):
        try s"def $name"
        catch case ex: Exception => throw ex
        finally pos += 1

def fromOne(l: Long): Long = 1 - (try l / l catch case _: ArithmeticException => 7L)
def ofHalf(s: String): Double = 0.5f * (try s.toDouble catch case _: NumberFormatException => 3.0)

@main def valtrystash(): Unit =
  val u = Unpickler(Reader())
  u.complete("f")
  u.complete("g")
  println(u.treeAtAddr.toList.sortBy(_._1.index))
  println(s"${fromOne(0)} ${fromOne(5)} ${ofHalf("4")} ${ofHalf("x")}")
