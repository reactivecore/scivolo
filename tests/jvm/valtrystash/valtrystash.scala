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

@main def valtrystash(): Unit =
  val u = Unpickler(Reader())
  u.complete("f")
  u.complete("g")
  println(u.treeAtAddr.toList.sortBy(_._1.index))
