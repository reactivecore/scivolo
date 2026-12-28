object I {
  inline def k: Int = 2
  inline def two(x: Int): Int = x + x
  inline def shown(inline x: Any): String = inline x match {
    case 1 => "one"
    case true => "true"
    case "ab" => "ab"
    case _ => "other"
  }
  inline def nested(inline x: Int): String = inline x match {
    case 2 => shown(x == 2) + shown(x + 1 == 4)
    case _ => shown(x - 1)
  }
}

object foldedselectors {
  var evaluated = List.empty[String]
  def one: 1 = { evaluated ::= "one"; 1 }
  def two: 2 = { evaluated ::= "two"; 2 }

  def same(x: => 1): Int = x
  def plus(x: => 1): Int = x + 1
  def ascribed(x: => 1): Int = (x: Int) + 1
  def both(x: => 1, y: => 2): Int = x * y
  def not(b: => true): Boolean = b == false
  class Kept(x: => 1) { def value: Int = x + 1 }

  def show(x: Any): Unit = { println(s"$x ${evaluated.reverse.mkString(" ")}"); evaluated = Nil }

  def main(args: Array[String]): Unit = {
    println(I.shown(I.two(1) == 2))
    println(I.shown(I.k == 2))
    println(I.shown(I.k - 1))
    println(I.shown(I.k + 1 == 4))
    println(I.nested(I.k))
    println(I.nested(1 + 1))
    show(same(one))
    show(plus(one))
    show(ascribed(one))
    show(both(one, two))
    show(not({ evaluated ::= "true"; true }))
    val kept = new Kept(one)
    show(kept.value)
    show(kept.value)
  }
}
