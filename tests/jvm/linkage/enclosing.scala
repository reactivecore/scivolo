package enclosing

trait W:
  def w: Int

class Base(val k: W)

class Sub extends Base(new W { def w = 6 })

class Captured extends (Int => Int):
  def apply(x: Int) =
    class Local:
      def v = x + 1
    new Local().v

class Spec:
  def should(body: => Unit): Unit = body
  should {
    object Days:
      val first = "mon"
    println(Days.first)
  }

object Main:
  def main(args: Array[String]): Unit =
    new Spec()
    println(s"${new Sub().k.w} ${new Captured()(2)}")
