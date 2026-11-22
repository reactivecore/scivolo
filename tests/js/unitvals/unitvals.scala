class Box(x: Int):
  val shown = println(s"Box $x")
  val empty: Null = null
  def get = shown

trait Logged:
  val logged: Unit = println("logged")

class Impl extends Logged

object Unitvals:
  val unit: Unit = ()

  def main(args: Array[String]): Unit =
    val b = new Box(1)
    println(b.get)
    println(b.empty)
    println(unit)
    println(new Impl().logged)
