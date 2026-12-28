package lib

import scala.annotation.targetName

def allocated(): (String, () => Unit) = ("dispatcher", () => println("shutdown"))

trait Dispatching:
  private val (d, shutdown) = allocated()
  def name: String = d
  def close(): Unit = shutdown()

object Sums:
  inline def sum(p: (Int, Int)): Int =
    val (x, y) = p
    x + y

case class Entry(key: Int, value: String)

trait Lazy:
  lazy val (a, b) = (1, "x")
  private lazy val (c, d) = (2, "y")
  def cd: String = d + c

trait LazyToo extends Lazy:
  lazy val (i: Int, (s: String, Entry(k, _))) = (3, ("z", Entry(4, "w")))
  private lazy val (c, d) = (a + 4, b)
  def cdToo: String = d + c

trait `<:Lazy`[A](x: A):
  private lazy val (c, `+-` @ _) = (x, List(x))
  private val (e, f) = (x, 6)
  def all: List[Any] = List(c, `+-`, e, f)

trait Qualified:
  protected[lib] val (g, shutdown) = allocated()
  private[lib] val (h, _) = allocated()
  @targetName("renamed") private lazy val t = 7
  def ght: String = g + h + t
