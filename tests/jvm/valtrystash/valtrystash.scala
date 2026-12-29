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

def join(a: Any, b: Any, s: String): String = s"$a $b $s"
def ofBlocks(i: Int, s: String): String =
  var n = i
  join({ n += 1; n }, { n += 1 }, try s catch case _: NumberFormatException => "b")
    + { n += 1; n.toLong } + (try n catch case _: NumberFormatException => 0)

def ofGeneric(is: List[Int], ls: Map[Int, Long], s: String): String =
  join(is.head, ls(1), try s catch case _: NumberFormatException => "b")

class Meter(val value: Double) extends AnyVal
def show(m: Meter, s: String): String = s + m.value
def ofMeters(m: Meter, ms: List[Meter], s: String): String =
  show(m, try s catch case _: NumberFormatException => "b")
    + show(ms.head, try s catch case _: NumberFormatException => "b")
    + show(if s.isEmpty then m else ms.head, try s catch case _: NumberFormatException => "b")
    + join(m.value, ms(0).value, try s catch case _: NumberFormatException => "b")

class Pair(val x: Any, val y: String)
def ofElement(as: Array[Addr], s: String): String =
  val p = Pair(as(0), try s catch case _: NumberFormatException => "p")
  "s" + as(1) + (try p.y catch case _: NumberFormatException => "e") + p.x

@main def valtrystash(): Unit =
  val u = Unpickler(Reader())
  u.complete("f")
  u.complete("g")
  println(u.treeAtAddr.toList.sortBy(_._1.index))
  println(s"${fromOne(0)} ${fromOne(5)} ${ofHalf("4")} ${ofHalf("x")}")
  println(ofElement(Array(Addr(1), Addr(2)), "t"))
  println(ofBlocks(1, "t"))
  println(ofGeneric(List(3), Map(1 -> 4L), "t"))
  println(ofMeters(Meter(1.5), List(Meter(2)), "t"))
