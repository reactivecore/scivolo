package droppedrefs

class R:
  def h = R.V(2).twice

object R:
  private class V(val x: Int) extends AnyVal:
    def twice = x * 2

class Outer[T]:
  class Inner(val x: T)

object Imported:
  val o = new Outer[String]
  import o.*
  def mk: String => Inner = x => new Inner(x)

object Casts:
  def attempt(body: => Any): String =
    try body.toString
    catch case e: ClassCastException => "CCE"

  def run(t: Boolean): String = attempt(t.asInstanceOf[Int])
  def local(t: Boolean): String = attempt({ def f(k: Int) = t && k > 0; f(3) }.asInstanceOf[Int])
  def cls(t: Boolean): String = attempt({ class L { def v = t }; L().v }.asInstanceOf[Int])

@main def Main(): Unit =
  println(R().h)
  println(Imported.mk("a").x)
  println(Casts.run(true))
  println(Casts.local(true))
  println(Casts.cls(true))
