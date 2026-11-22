import extractors.*

object Extractors {
  def eval(e: Expr): Int = e match {
    case Num(n) => n
    case Add(Num(0), r) => eval(r)
    case Add(l, r) => eval(l) + eval(r)
    case Name(s) => s.length
    case Zero => 0
  }

  def main(args: Array[String]): Unit = {
    println(eval(Add(Num(1), Add(Num(0), Name("abc")))))
    Pair(1, "one") match { case Pair(i, s) => println(s"$i $s") }
    Many(1, 2, 3) match {
      case Many(a, rest*) => println(s"$a ${rest.toList}")
    }
    Many() match {
      case Many() => println("none")
      case _ => println("some")
    }
    Prefixed("p", "x", "y") match { case Prefixed(p, xs*) => println(p + xs.mkString) }
    Meter(2.5) match { case Meter(v) => println(v) }
    Empty() match { case Empty() => println("empty") }
    Holder.Inner(4) match { case Holder.Inner(k) => println(k) }
    val Pair(x, y) = Pair('a', 2.0)
    println(s"$x $y")
    println(Name.unapply(Name("u")))
    println(List(Num(1), Name("z")).collect { case Num(n) => n })
  }
}
