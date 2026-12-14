object TransparentFunctions:
  class Adder(n: Int) { def apply(x: Int): Int = n + x; def update(i: Int, s: String): Unit = println(s"$n $i $s") }

  transparent inline def tr: Any = (x: Int) => x
  transparent inline def of(n: Int): AnyRef = new Adder(n)
  transparent inline def two: Any = (x: Int, y: String) => y * x
  transparent inline def curried: Any = (x: Int) => (y: Int) => x - y
  transparent inline def generic[T](t: T): Any = (f: T => String) => f(t)
  object Path { transparent inline def member: Any = Array(7, 8, 9) }

  val a = tr(3)
  def main(args: Array[String]): Unit =
    println(a)
    val typed: Int = tr(4)
    println(typed)
    println(of(10)(5))
    println(two(2, "ab"))
    println(curried(7)(2))
    println(generic(41)(n => (n + 1).toString))
    println(Path.member(1))
    of(1)(2) = "three"
