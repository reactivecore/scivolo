package codeshapes

trait Inner:
  self: Holder.type =>
  abstract class Run:
    def run(): Int

object Holder extends Inner:
  def made(): Int = new Run { def run() = 4 }.run()

class Fields:
  var unit: Unit = compiletime.uninitialized

class Chan:
  private val nul: Null = null
  def show(): Unit = println(nul)

object Main:
  def n0: Null = null
  def nullToArray(): Array[Int] = n0.asInstanceOf[Array[Int]]
  def nullCall(): String =
    val m = null
    try m.toString
    catch case _: NullPointerException => "npe"
  def nothing(): String = "a" + ???
  def tailLong(t: (Int, Int, Int, Int, Int, Int, Int)): (Int, Int, Int, Int, Int, Int) = t.tail
  def main(args: Array[String]): Unit =
    val f = Fields()
    f.unit = ()
    Chan().show()
    println(nullToArray() == null)
    println(s"${Holder.made()} ${nullCall()} ${tailLong((1, 2, 3, 4, 5, 6, 7))}")
