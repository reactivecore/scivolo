import scala.annotation.static

trait Poll:
  def apply(n: Int): Int

class Task(val n: Int)

object Task:
  println("init Task")
  @static def run(body: Poll => Int): Int =
    body(new Poll { def apply(n: Int) = n + 1 })
  @static def capturing(k: Int): Poll =
    new Poll:
      val twice = k * 2
      lazy val late = twice + k
      def apply(n: Int) = this.late + List(n).map(_ + k).sum
  @static def inner(k: Int): Int =
    class Counter(start: Int):
      private var count = start
      def next(): Int = { count += k; count }
      class Step { def twice(): Int = { next(); next() } }
    object Once { val value = k * 100 }
    val c = new Counter(1)
    new c.Step().twice() + Once.value
  @static def sam(k: Int): Poll = n => n * k
  @static def generic[A](a: A, xs: List[A]): Iterator[A] =
    new Iterator[A]:
      private var rest = a :: xs
      def hasNext = rest.nonEmpty
      def next() = { val h = rest.head; rest = rest.tail; h }

sealed abstract class Same[A, B] extends (A => B)

object Same:
  println("init Same")
  @static private val instance: Same[Any, Any] = new Same[Any, Any] { def apply(a: Any) = a }
  @static val poll: Poll = new Poll { val k = 5; def apply(n: Int) = List(n).map(_ * k).sum }
  given refl[A]: Same[A, A] = instance.asInstanceOf[Same[A, A]]

@main def Test(): Unit =
  println(Task.run(x => x(20)))
  println(Task.capturing(3)(4))
  println(Task.inner(7))
  println(Task.sam(6)(7))
  println(Task.generic(1, List(2, 3)).toList)
  println(Same.poll(4))
  println(summon[Same[Int, Int]](9))
  println(Task.run(x => x(20)).getClass)
  println(Task.capturing(3).getClass.getName)
