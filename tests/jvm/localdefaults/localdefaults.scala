class Matcher
class Verb(left: String) {
  def should(f: => Unit): Unit = f
  def should(m: Matcher): Unit = ()
}
def in(f: => Any): Unit = f

def retyped(): Unit =
  Verb("a").should {
    in {
      def check(s: String, f: String => String = _.trim): Unit = println(f(s))
      check(" a ")
    }
    in {
      def check(s: String, f: String => String = _.trim): Unit = println(f(s))
      check(" b ")
    }
  }

def nested(flag: Boolean): Unit =
  if flag then
    def show(x: Int, f: Int => String = n => s"int $n"): Unit = println(f(x))
    show(1)
  else
    def show(x: String, f: String => String = _.toUpperCase): Unit = println(f(x))
    show("b")
    locally {
      def show(x: Long, f: Long => Long = _ + 1): Unit = println(f(x))
      show(41L)
    }
@main def localdefaults(): Unit =
  nested(true)
  nested(false)
  def outer(x: Int, f: Int => Int = _ * 2): Int =
    def outer(x: String, f: String => Int = _.length): Int = f(x)
    f(x) + outer("abc")
  println(outer(5))
  retyped()
