import scala.annotation.static

trait Poll:
  def apply(n: Int): Int

class Task(val n: Int)

object Task:
  println("init Task")
  @static def nested(k: Int): Int =
    def poll(m: Int): Poll = new Poll { def apply(n: Int) = n + m + k }
    poll(2)(3)
  @static def deeper(k: Int): Int =
    def outer(m: Int): Int =
      class Add(j: Int) extends Poll:
        def apply(n: Int) = List(n).map(_ + j + m + k).sum
      def made(j: Int) = new Add(j)
      made(1)(2)
    outer(10)

@main def Test(): Unit =
  println("main")
  println(Task.nested(1))
  println(Task.deeper(100))
