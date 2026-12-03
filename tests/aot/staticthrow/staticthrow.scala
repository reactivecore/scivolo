import scala.annotation.static

class Bad
object Bad:
  @static val x: Int = throw new RuntimeException("bad")

@main def staticthrow(): Unit =
  println("main")
  println(Bad.x)
