import scala.annotation.static

trait Poll:
  def apply(n: Int): Int

class S
object S:
  println("init S")
  @static def count(n: Int): Int =
    def go(i: Int): Int = if i == 0 then 0 else 1 + go(i - 1)
    go(n)

  @static def captured(n: Int, step: Int): Int =
    def go(i: Int): Int = if i <= 0 then 0 else step + go(i - 1)
    def twice(i: Int): Int =
      def inner(j: Int): Int = go(j) * 2
      inner(i)
    twice(n)

  @static def withLambda(xs: List[Int], k: Int): List[Int] =
    def scale(x: Int): Int = x * k
    xs.map(x => scale(x) + 1)

  @static var calls: Int = 0
  @static def counting(n: Int): Int =
    def bump(): Unit = calls += 1
    (1 to n).foreach(_ => bump())
    calls

  @static def nested(k: Int): Int =
    def poll(m: Int): Poll = new Poll { def apply(n: Int) = n + m + k }
    poll(2)(3)

class R
object R:
  println("init R")
  @static def count(n: Int): Int =
    def go(i: Int): Int = if i == 0 then 0 else 1 + go(i - 1)
    go(n)
  @static def viaVal(k: Int): Int =
    val g = {
      def h(i: Int) = i + k
      (x: Int) => h(x) * 2
    }
    g(3)
  @static def nestedVal(k: Int): Int =
    def outer(j: Int): Int =
      val v = { def inner(i: Int) = i + j + k; inner(1) }
      v
    outer(10)

@main def staticlocaldefs(): Unit =
  println("main")
  println(R.count(2))
  println(R.viaVal(1))
  println(R.nestedVal(100))
  println(S.count(3))
  println(S.captured(4, 3))
  println(S.withLambda(List(1, 2, 3), 10))
  println(S.counting(5))
  println(S.nested(1))
