// Macros that use a tree with definitions twice, as ScalaTest's `assert(intercept[E](f) === x)`.
abstract class Steps:
  private var seen = List.empty[String]
  def step(f: PartialFunction[Any, String]): Unit = seen = f.applyOrElse(1, _ => "none") :: seen
  override def toString: String = seen.reverse.mkString("Steps(", ", ", ")")

object Main:
  var count = 0
  def next(by: Int = 1)(using scale: Int): Int =
    count += by * scale
    count

  inline def caught(inline f: Any): String =
    try
      f
      "nothing"
    catch case e: RuntimeException => e.getMessage

  inline def named(f: => Any, name: String): String =
    val shown = s"$name: $f"
    shown

  def main(args: Array[String]): Unit =
    given Int = 10
    println(Twice.twice(next()))
    println(Twice.twice {
      val a = next(by = 2)
      def b(n: Int): Int = if n == 0 then a else b(n - 1)
      lazy val c = b(2) + 1
      c
    })
    println(Twice.twice(caught(sys.error(s"failed $count"))))
    println(Twice.twice(named(next(), "named")))
    println(Twice.twice(List(1, 2, 3).map { case n if n > count => n; case n => -n }))
    println(Twice.twice(Option(3) match { case Some(n) => n + 1; case None => 0 }))
    println(Twice.twice(new Steps {
      val one = 1
      step { case `one` => "one" }
      { val two = 2; step { case n: Int if n < two => s"$n below $two" } }
      locally { class Inner { def three = s"three $one" }; step { case _ => new Inner().three } }
    }.toString))
    println(Nested.show)
