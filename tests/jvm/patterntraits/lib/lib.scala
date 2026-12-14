package lib

def allocated(): (String, () => Unit) = ("dispatcher", () => println("shutdown"))

trait Dispatching:
  private val (d, shutdown) = allocated()
  def name: String = d
  def close(): Unit = shutdown()

object Sums:
  inline def sum(p: (Int, Int)): Int =
    val (x, y) = p
    x + y
