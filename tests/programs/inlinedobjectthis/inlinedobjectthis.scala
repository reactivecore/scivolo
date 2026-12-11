trait Shower:
  def show: String

object Deriv:
  val tag = "t-"
  inline def make(n: Int): Shower = new Shower:
    def show = Deriv.this.tag + n

class Suite:
  def check(body: => Unit): Unit = body
  def run(): Unit = check {
    println(Deriv.make(1).show)
  }

@main def inlinedobjectthis(): Unit =
  Suite().run()
