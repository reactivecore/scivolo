import scala.concurrent.duration.*

class Days(val n: Int):
  override def toString = s"D$n"

class Source(i: Int):
  def days: Days = Days(i)
  def days(unit: String): String = unit * i

class Target:
  def f(i: Int): Int = i
  def f(d: String): String = d
  def g(i: Int, h: Int => Int): Int = i
  def g(d: String, h: Int => Int): String = d
  def apply(i: Int): Int = i
  def apply(d: String): String = d

implicit class TargetOps(o: Target):
  def f(d: Days): Days = Days(d.n * 2)
  def g(d: Days, h: Int => Int): Days = Days(h(d.n))

class Applied { def apply(d: Days): Days = Days(d.n * 3) }
given Conversion[Target, Applied] = _ => Applied()

class Amount:
  def value: BigInt = BigInt(5)
  def value(i: Int): Int = i

@main def overloadedviewarguments(): Unit =
  println(2 * 3.days)
  println(2.0 * 500.millis)
  println(2 * 3.days.toHours)
  val target = Target()
  println(target.f(Source(3).days))
  println(target `f` Source(4).days)
  println(target.g(Source(3).days, _ + 1))
  println(target(Source(3).days))
  println(target.f(Source(2).days("x")))
  println(2 * Amount().value + 7L * Amount().value(3))
